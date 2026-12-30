// Plan 74, 15-1: translates vanilla's world generation passes from C# (pristine/) to Rust (rust/crates/trs_worldgen/src/generated/). Run by run.sh.
//
// The input is a list of pass names. For each pass the lambda in WorldGen.AddPasses is translated, and with it every method, property, static field
// and class field it reaches. The work is done on Roslyn's operation tree, where conversions, default arguments and operator types are explicit.
// Anything the translator does not know is an error with its place in the source; nothing is guessed and no half translation is written.
//
// How C# maps to Rust (support code: rust/crates/trs_worldgen/src/rt.rs, tile.rs, vals.rs):
//   static field            g.<class>.<field>, a Var<T> (get/set)      class object   Ref<T> with Var fields; structs are plain Copy types
//   Main.tile[x, y]         g.grid.at(x, y), a TileRef                 T[], List<T>   Arr<T>, List<T>, shared like in C#
//   genRand, Main.rand      g.rand                                     method         <class>::<method>(g, [this,] args), overloads get a type suffix
using System; using System.Collections.Generic; using System.Globalization; using System.IO; using System.Linq; using System.Text;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

class Unsupported : Exception { public Unsupported(SyntaxNode at, string what) : base(Program.Place(at) + ": " + what) { } }

static class Program
{
	public static string Place(SyntaxNode n)
	{
		if (n == null) return "?";
		var s = n.GetLocation().GetLineSpan();
		string t = n.ToString().Replace("\n", " ").Replace("\t", "");
		return Path.GetFileName(s.Path) + ":" + (s.StartLinePosition.Line + 1) + " `" + (t.Length > 90 ? t.Substring(0, 90) + "..." : t) + "`";
	}

	static int Main(string[] a)
	{
		// refs.rsp of the pristine build, file with the pass names, output folder
		var refs = new List<string>(); var src = new List<string>();
		foreach (string l in File.ReadLines(a[0]).Select(l => l.Trim()))
			if (l.StartsWith("-r:")) refs.Add(l.Substring(3).Trim('"')); else if (l.Length > 0 && !l.StartsWith("-")) src.Add(l.Trim('"'));
		var opt = new CSharpParseOptions(LanguageVersion.Latest);
		// The game reads two more things: what the host tells the client (HostWrite.cs), and the fields of vanilla it looks at (`open FILE NAME...` in play.txt).
		bool state = a.Length > 4 && a[3] == "state";
		if (state) foreach (string own in new[] { "HostWrite.cs", "NetWire.cs", "ModHooks.cs" }) src.Add(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(a[1])), own));
		var opened = state ? File.ReadLines(a[4]).Where(l => l.StartsWith("open ")).Select(l => l.Split(' ')).ToDictionary(l => l[1], l => string.Join("|", l.Skip(2))) : new Dictionary<string, string>();
		string Source(string p) => NetSource.Fit(p, Opened(p), state);
		string Opened(string p) => opened.TryGetValue(Path.GetFileName(p), out string names) ? System.Text.RegularExpressions.Regex.Replace(File.ReadAllText(p), @"\b(private|protected)(?=[^\n;=()]*\b(" + names + @")\b\s*($|[;=:(\r\n]))", "internal", System.Text.RegularExpressions.RegexOptions.Multiline) : File.ReadAllText(p);
		var trees = src.AsParallel().AsOrdered().Select(p => CSharpSyntaxTree.ParseText(Source(p), opt, p)).ToList();
		var c = CSharpCompilation.Create("x", trees, refs.Where(File.Exists).Distinct().Select(r => MetadataReference.CreateFromFile(r)), new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true));
		var passes = File.ReadLines(a[1]).Select(l => l.Split('#')[0].Trim()).Where(l => l.Length > 0).ToList();
		// `state LIST OUT`: plan 75, the state of the whole running game (GameState below).
		if (a.Length > 4 && a[3] == "state") return GameState.Write(new Translator(c), c, passes, File.ReadLines(a[4]).Select(l => l.Split('#')[0].Trim()).Where(l => l.Length > 0).ToList(), a[2]);
		var t = new Translator(c);
		t.Run(passes);
		if (t.Errors.Count > 0)
		{
			foreach (string e in t.Errors) Console.Error.WriteLine("not translated: " + e);
			Console.Error.WriteLine(t.Errors.Count + " errors, nothing written (" + t.MethodCount + " methods would translate)");
			return 1;
		}
		Directory.CreateDirectory(a[2]);
		foreach (var f in t.Files()) File.WriteAllText(Path.Combine(a[2], f.Key), f.Value);
		Console.WriteLine($"{passes.Count(p => !p.StartsWith("method ") && !p.StartsWith("delegate ") && !p.StartsWith("function "))} passes, {t.MethodCount} methods, {t.Files().Values.Sum(v => v.Count(ch => ch == '\n'))} lines");
		return 0;
	}
}

/// What the translator knows about the running game while a world is generated.
static class Facts
{
	// Flags that have one value from the first pass to the last. The translator stops at code that writes one, and worldgen_check compares them with
	// vanilla's state after every pass. The network mode is the server's, where the reference worlds are made (a client in single player has 0; what a
	// pass does is the same, only effects nobody sees differ). Conditions on them are decided here and the dead branches are not translated: that is most of the engine code the shared tile methods mention.
	public static readonly Dictionary<string, object> Fixed = new Dictionary<string, object>
	{
		["Terraria.WorldGen.isGeneratingOrLoadingWorld"] = true, ["Terraria.WorldGen.generatingWorld"] = true, ["Terraria.WorldGen.generatingWorldOnThisThread"] = true,
		["Terraria.Main.netMode"] = 2, ["Terraria.Main.gameMenu"] = true, ["Terraria.Main.dedServ"] = true,
	};

	// Classes of the running game. A value of such a type is `Cut` in Rust, and code that would use one is `cut("name")`: it ends the run with the
	// name (no `catch` holds it), so reaching one is seen at once.
	static readonly string[] CutTypes = { "Terraria.Player", "Terraria.NPC", "Terraria.Projectile", "Terraria.WorldItem", "Terraria.Dust", "Terraria.Gore", "Terraria.NetMessage", "Terraria.Entity", "Terraria.Netplay", "Terraria.CombatText",
		"Terraria.SceneMetrics", "Terraria.Wiring", "Microsoft.Xna.Framework.Color", "Terraria.Lighting", "Terraria.Recipe", "Terraria.RemoteClient", "Terraria.MessageBuffer", "Terraria.Graphics.", "Terraria.Net.", "Terraria.UI.", "Terraria.GameContent.UI.", "Terraria.Audio.", "Terraria.Localization.", "Terraria.Social.", "Terraria.Achievements.",
		"Terraria.GameContent.Achievements.", "Terraria.GameContent.Creative.", "Terraria.Map.", "Terraria.GameContent.Events.", "Terraria.Chat.", "Terraria.GameContent.Tile_Entities.", "Terraria.DataStructures.TileEntity", "Terraria.GameContent.TextureAssets",
		"Terraria.GameContent.Drawing.", "Terraria.GameContent.ItemDropRules.", "Terraria.GameContent.TeleportPylonsSystem", "Terraria.GameContent.FixExploitManEaters", "Terraria.Testing.", "Terraria.IO.", "Microsoft.Xna.Framework.Graphics.", "Microsoft.Xna.Framework.Audio.", "ReLogic.Content." };

	// Values that only say where something came from. Making or passing one does nothing.
	static bool Inert(string f) => Outside == null && (f == "Terraria.DataStructures.IEntitySource" || f.StartsWith("Terraria.DataStructures.EntitySource_") || f.StartsWith("Terraria.DataStructures.AEntitySource_"));
	public static bool IsInert(ITypeSymbol t) => t != null && (Play ? t.ToDisplayString() == "System.Exception" : Inert(t.ToDisplayString()));
	/// In the running game a source is the name of its class (`Source` in rt.rs); what else it says is not kept yet.
	public static bool IsSource(ITypeSymbol t) => Play && t != null && Inert(t.ToDisplayString());

	// ---- the running game (plan 75, 15b-1) ----
	/// Set while code of the running game is translated (play.txt), in place of what is known about world generation.
	public static bool Play;
	/// `later NAME`: methods and classes that belong to a later step of plan 75. A call ends the run with the name.
	public static List<string> Later = new List<string>();
	/// Classes outside the game whose small methods are still translated: they only put a message together.
	static readonly HashSet<string> Packing = new HashSet<string> { "Terraria.UI.ItemSlot.CanEquipBothAccessories", "Terraria.NetMessage.SendTileSquare", "Terraria.NetMessage.SendObjectPlacement", "Terraria.NetMessage.SendTemporaryAnimation", "Terraria.NetMessage.SendTravelShop", "Terraria.WorldBuilding.WorldUtils.ClampToWorld" };
	public static readonly HashSet<string> Skip = new HashSet<string>();
	/// `mark METHOD FUNCTION`: the method first calls crate::tell::FUNCTION and holds what it gives until it returns.
	public static readonly Dictionary<string, string> Marks = new Dictionary<string, string>();
	public static void BeginPlay()
	{
		Play = true;
		Fixed.Clear();
		foreach (string f in new[] { "Terraria.WorldGen.generatingWorld", "Terraria.WorldGen.generatingWorldOnThisThread", "Terraria.Main.gameMenu" }) Fixed[f] = false;
		// Single player (0) or server (2), as the running game says; never a client of somebody else's server (`Known`). The window is another program's.
		Fixed["Terraria.Main.dedServ"] = true;
		Answers.Clear(); Read.Clear(); Write.Clear(); Silent.Clear(); SilentMethods.Clear();
	}

	/// Who is told how the check of a room went: only whether its reason is shown as a text counts (the pictures over the room are the client's).
	public static bool RoomFeedback(ITypeSymbol t) => Outside != null && t.ToDisplayString().StartsWith("Terraria.DataStructures.IRoomCheckFeedback");
	/// A stream in memory, and what reads from it and writes to it: one Rust type (trs_worldgen's io.rs). The files themselves are native code.
	public static bool IsStream(ITypeSymbol t) => Outside != null && t.ToDisplayString() is "System.IO.BinaryReader" or "System.IO.BinaryWriter" or "System.IO.Stream" or "System.IO.MemoryStream" or "Terraria.Net.NetPacket";
	/// What a room check writes on: every use starts by clearing it.
	public static bool Scribble(ITypeSymbol t) => Outside != null && t.ToDisplayString() is "Terraria.Utilities.BitSet2D" or "System.Collections.Generic.Stack<Microsoft.Xna.Framework.Point>";
	/// Set while the state of the running game is written: what is outside it (state.txt), in place of `CutTypes`.
	public static Func<ITypeSymbol, bool> Outside;
	/// A text for people: what it says in the game's language, a string (`given::text`). The state holds none of these objects.
	public static bool IsText(ITypeSymbol t) => Play && t != null && t.ToDisplayString() is "Terraria.Localization.LocalizedText" or "Terraria.Localization.NetworkText";
	/// `object`: one of the few things the game keeps in such a variable (`Any` in entity.rs).
	public static bool IsAny(ITypeSymbol t) => Outside != null && t != null && t.SpecialType == SpecialType.System_Object && (Play || KeepingAny);
	public static bool KeepingAny;
	public static bool IsCut(ITypeSymbol t)
	{
		if (t == null) return false;
		if (IsText(t) || IsAny(t)) return false;
		if (Outside != null && t is INamedTypeSymbol { OriginalDefinition: { SpecialType: SpecialType.System_Nullable_T } } nu) return IsCut(nu.TypeArguments[0]);
		if (IsSource(t) || Play && t.ToDisplayString() == "Terraria.Tile" || IsStream(t) || Scribble(t)) return false;
		if (Outside != null) return t is IArrayTypeSymbol o ? IsCut(o.ElementType) : t is INamedTypeSymbol { IsGenericType: true } og && og.TypeArguments.Any(IsCut) || Outside(t);
		if (t.ToDisplayString() == "System.Collections.Generic.List<Microsoft.Xna.Framework.Color>") return false;
		if (t is IArrayTypeSymbol a) return IsCut(a.ElementType);
		if (t is INamedTypeSymbol g && g.IsGenericType && g.TypeArguments.Any(IsCut)) return true;
		if (t.TypeKind == TypeKind.TypeParameter || t.TypeKind == TypeKind.Enum) return false;
		string f = t.ToDisplayString();
		return Inert(f) || f != "Terraria.GameContent.Events.BirthdayParty" && CutTypes.Any(c => c.EndsWith(".") ? f.StartsWith(c) : f == c || f.StartsWith(c + "."));
	}

	// Calls with a known answer during generation. The arguments are still computed: they can draw random numbers.
	public static readonly Dictionary<string, string> Answers = new Dictionary<string, string>
	{
		// A pause to show the progress.
		["System.Threading.Thread.Sleep"] = "()",
		["Terraria.Main.ShouldShowInvisibleBlocksAndWalls"] = "crate::given::show_invisible_blocks_and_walls()",
		["Terraria.Dust.NewDust"] = "crate::given::NO_DUST", ["Terraria.Gore.NewGore"] = "crate::given::NO_GORE", ["Terraria.Item.NewItem"] = "crate::given::NO_ITEM", ["Terraria.Dust.NewDustDirect"] = "Cut", ["Terraria.Gore.NewGoreDirect"] = "Cut", ["Terraria.Player.FindClosest"] = "0u8",
	};
	// Fields of the running game the generator may read.
	public static readonly Dictionary<string, string> Read = new Dictionary<string, string> {
		// Never written.
		["Terraria.SceneMetrics.ShimmerTileThreshold"] = "300i32",
		// True only while a wire signal runs.
		["Terraria.Wiring.running"] = "false",
		// Only the seed of a new `Main.rand` where there is none; there is one.
		["System.DateTime.Ticks"] = "0i64", ["System.DateTime.Now"] = "()", ["System.DateTime.Month"] = "g.today.get().0", ["System.DateTime.Day"] = "g.today.get().1", ["Terraria.IO.WorldFileData.GameMode"] = "g.game_mode.get()", ["Terraria.IO.WorldFileData.Seed"] = "g.seed.get()", ["Terraria.Player.chest"] = "-1", ["Terraria.Item.axe"] = "0i32", ["Terraria.Player.active"] = "false", ["string.Empty"] = "Str::new(\"\")" };
	// What the generator says about the world file.
	public static readonly Dictionary<string, string> Write = new Dictionary<string, string> { ["Terraria.IO.WorldFileData.WorldId"] = "g.world_id" };
	// Fields that are never null.
	public static readonly HashSet<string> Present = new HashSet<string> { "Terraria.Main.ActiveWorldFileData", "Terraria.Main.rand" };
	// Calls that do nothing during generation: sounds, messages to clients that do not exist, the map's redraw list.
	public static readonly HashSet<string> Silent = new HashSet<string> { "Terraria.Audio.SoundEngine", "Terraria.NetMessage", "Terraria.Map.MapUpdateQueue", "Terraria.Testing.Invariant", "Terraria.GameContent.Achievements.AchievementsHelper" };
	// Writes into these change nothing anybody sees: `NewDust` and `NewGore` gave the spare entry.
	public static bool Scratch(ITypeSymbol t) => t != null && Outside == null && (t.ToDisplayString() is "Terraria.Dust" or "Terraria.Gore" || !Play && t.ToDisplayString() == "Terraria.Projectile");
	// Plain static values of an engine class (which bosses are beaten) and the data of items are part of the generator's state; what items do is not.
	// The checks of mannequins, hat racks, weapon racks and pylons are tile code that happens to live with their tile entities, and so are the checks of a spawn point.
	static bool TileCheck(ISymbol m) => m is IMethodSymbol { IsStatic: true } && (m.Name is "Framing_CheckTile" or "IsBreakable" or "GetPylonStyleFromTile" or "GetPylonItemTypeFromTileStyle" || m.Name.StartsWith("Spawn_") && m.ContainingType.ToDisplayString() == "Terraria.Player");
	public static bool IsCutMember(ISymbol m) => Play ? (IsCut(m.ContainingType) || IsSource(m.ContainingType)) && !Packing.Contains(m.ContainingType.ToDisplayString() + "." + m.Name) : TileCheck(m) ? false : m.ContainingType.ToDisplayString() == "Terraria.Item" ? m is IMethodSymbol { MethodKind: MethodKind.Ordinary, IsStatic: false }
		: IsCut(m.ContainingType) && !(m is IFieldSymbol { IsStatic: true } f && m.ContainingType.ToDisplayString() == "Terraria.NPC" && Translator.Prim(f.Type) != null);
	public static readonly HashSet<string> SilentMethods = new HashSet<string> { "Terraria.Player.InterruptItemUsageIfOverTile" };
}

sealed class Translator
{
	readonly Compilation _c;
	public readonly List<string> Errors = new List<string>();
	readonly Queue<ISymbol> _queue = new Queue<ISymbol>();
	readonly HashSet<ISymbol> _seen = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
	readonly SortedDictionary<string, SortedDictionary<string, string>> _modules = new SortedDictionary<string, SortedDictionary<string, string>>(StringComparer.Ordinal);
	readonly Dictionary<string, INamedTypeSymbol> _moduleOwner = new Dictionary<string, INamedTypeSymbol>();
	// class -> its used static / instance fields: rust name -> (C# name in the dump, rust type)
	readonly SortedDictionary<string, SortedDictionary<string, (string cs, string ty)>> _statics = new SortedDictionary<string, SortedDictionary<string, (string, string)>>(StringComparer.Ordinal);
	readonly SortedDictionary<string, SortedDictionary<string, (string cs, string ty)>> _classFields = new SortedDictionary<string, SortedDictionary<string, (string, string)>>(StringComparer.Ordinal);
	readonly Dictionary<string, string> _structs = new Dictionary<string, string>();
	readonly Dictionary<string, string> _passFns = new Dictionary<string, string>();
	List<(string name, string weight, string condition)> _order = new List<(string, string, string)>();
	public int MethodCount;
	readonly List<(string name, string path, string type)> _delegates = new List<(string, string, string)>();
	readonly List<IMethodSymbol> _roots = new List<IMethodSymbol>();

	public Translator(Compilation c) { _c = c; }

	// ---- names ----

	static readonly HashSet<string> Keywords = new HashSet<string>("as break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type unsafe use where while async await abstract become box do final macro override priv try typeof unsized virtual yield gen g this".Split(' '));

	public static string Snake(string s)
	{
		var b = new StringBuilder();
		s = s.TrimStart('_');
		for (int i = 0; i < s.Length; i++)
		{
			char ch = s[i];
			if (char.IsUpper(ch) && i > 0 && s[i - 1] != '_' && (!char.IsUpper(s[i - 1]) || (i + 1 < s.Length && char.IsLower(s[i + 1])))) b.Append('_');
			b.Append(char.ToLowerInvariant(ch));
		}
		string r = b.ToString();
		return Keywords.Contains(r) ? r + "_" : r;
	}

	static readonly Dictionary<ISymbol, Dictionary<string, string>> VarNames = new Dictionary<ISymbol, Dictionary<string, string>>(SymbolEqualityComparer.Default);
	/// The name of a variable or parameter. `damage` and `Damage` in one method are two variables: the later one gets a number.
	public static string VarName(ISymbol v)
	{
		ISymbol m = v.ContainingSymbol;
		while (m.ContainingSymbol is IMethodSymbol or IFieldSymbol or IPropertySymbol) m = m.ContainingSymbol;
		if (!VarNames.TryGetValue(m, out var names))
		{
			var all = (m as IMethodSymbol)?.Parameters.Select(p => p.Name) ?? Enumerable.Empty<string>();
			foreach (var d in m.DeclaringSyntaxReferences.Select(r => r.GetSyntax()))
				all = all.Concat(d.DescendantNodes().Select(n => n switch { VariableDeclaratorSyntax x => x.Identifier.ValueText, ParameterSyntax x => x.Identifier.ValueText, SingleVariableDesignationSyntax x => x.Identifier.ValueText, ForEachStatementSyntax x => x.Identifier.ValueText, CatchDeclarationSyntax x => x.Identifier.ValueText, _ => null }).Where(n => !string.IsNullOrEmpty(n)));
			VarNames[m] = names = new Dictionary<string, string>();
			var used = new HashSet<string>();
			foreach (string n in all.Distinct())
			{
				string r = Snake(n), name = r;
				for (int k = 2; !used.Add(name); k++) name = r.TrimEnd('_') + "_v" + k;
				names[n] = name;
			}
		}
		return names.TryGetValue(v.Name, out string found) ? found : Snake(v.Name);
	}

	public static string CsName(INamedTypeSymbol t)
	{
		string n = t.MetadataName;
		for (var o = t.ContainingType; o != null; o = o.ContainingType) n = o.MetadataName + "+" + n;
		return t.ContainingNamespace.ToDisplayString() + "." + n;
	}

	public IMethodSymbol TileEntityMethod(string name) => _c.GetTypeByMetadataName("Terraria.DataStructures.TileEntity").GetMembers(name).OfType<IMethodSymbol>().Single(m => m.IsStatic && m.Parameters.Length == 3 && !m.IsGenericMethod);
	public string Module(INamedTypeSymbol t)
	{
		string n = Snake(t.Name);
		for (var o = t.ContainingType; o != null; o = o.ContainingType) n = Snake(o.Name) + "_" + n;
		n = n.TrimEnd('_');
		if (_moduleOwner.TryGetValue(n, out var owner) && !SymbolEqualityComparer.Default.Equals(owner, t)) n = Snake(t.ContainingNamespace.Name) + "_" + n;
		_moduleOwner[n] = t;
		if (!_modules.ContainsKey(n)) _modules[n] = new SortedDictionary<string, string>(StringComparer.Ordinal);
		return n;
	}

	// Two C# names of one class that only differ in case or a leading underscore (GenVars.JungleX and jungleX): the later one gets a number.
	string MemberName(ISymbol m)
	{
		if (m is IPropertySymbol { IsIndexer: true }) return "item";
		string n = Snake(m.Name);
		var same = m.ContainingType.GetMembers().Where(o => (o is IFieldSymbol f && f.AssociatedSymbol == null || o is IPropertySymbol) && Snake(o.Name) == n).ToList();
		int i = same.FindIndex(o => SymbolEqualityComparer.Default.Equals(o, m));
		if (n == "kind") n = "kind_";
		return i > 0 ? n + (i + 1) : n;
	}

	string TypeSuffix(ITypeSymbol t)
	{
		if (t is IArrayTypeSymbol at) return TypeSuffix(at.ElementType) + "s";
		if (t.TypeKind == TypeKind.Enum) return Snake(t.Name);
		string p = Prim(t);
		if (p != null) return p;
		if (t is INamedTypeSymbol nt && nt.IsGenericType) return Snake(nt.Name) + "_" + string.Join("_", nt.TypeArguments.Select(TypeSuffix));
		return Snake(t.Name);
	}

	readonly Dictionary<string, ISymbol> _writtenBy = new Dictionary<string, ISymbol>();
	public string MethodName(IMethodSymbol m)
	{
		if (m.MethodKind == MethodKind.PropertyGet) return "get_" + MemberName(m.AssociatedSymbol).TrimEnd('_') + (Facts.Outside != null && m.ContainingType.GetMembers("Get" + m.AssociatedSymbol.Name).Length > 0 ? "_value" : "");
		if (m.MethodKind == MethodKind.PropertySet) return "set_" + MemberName(m.AssociatedSymbol).TrimEnd('_');
		if (m.MethodKind == MethodKind.StaticConstructor) return "static_new";
		string n = m.MethodKind == MethodKind.Constructor ? "new" : Snake(m.Name);
		// `_UpdateEntities` beside `UpdateEntities`.
		if (m.Name[0] == '_' && m.ContainingType.GetMembers().OfType<IMethodSymbol>().Any(o => o.Name != m.Name && Snake(o.Name) == n)) n += "_inner";
		// Beside the function that sets up an object (`InitPath`).
		if (Facts.Outside != null && n == "init" && HasInit(m.ContainingType)) n = "init_";
		bool overloaded = m.ContainingType.GetMembers().OfType<IMethodSymbol>().Count(o => o.MethodKind == m.MethodKind && (m.MethodKind == MethodKind.Constructor ? !o.IsImplicitlyDeclared : Snake(o.Name) == Snake(m.Name) && (o.Name[0] == '_') == (m.Name[0] == '_'))) > 1;
		var ps = m.Parameters.Where(p => !Dropped(p.Type)).ToList();
		// `operator int(ProjectileKey)` beside `operator float(ProjectileKey)`.
		if (m.MethodKind == MethodKind.Conversion && m.ContainingType.GetMembers(m.Name).OfType<IMethodSymbol>().Any(o => !SymbolEqualityComparer.Default.Equals(o, m) && SymbolEqualityComparer.Default.Equals(o.Parameters[0].Type, m.Parameters[0].Type))) n += "_to_" + TypeSuffix(m.ReturnType);
		// Overloads that differ only in a parameter that is not one in Rust.
		bool twin = ps.Count < m.Parameters.Length && m.ContainingType.GetMembers(m.Name).OfType<IMethodSymbol>().Any(o => !SymbolEqualityComparer.Default.Equals(o, m) && o.Parameters.Length == ps.Count && o.Parameters.Zip(ps, (a, b) => SymbolEqualityComparer.Default.Equals(a.Type, b.Type)).All(x => x));
		string r = twin ? n + "_with_progress" : overloaded && ps.Count > 0 ? n.TrimEnd('_') + "_" + string.Join("_", ps.Select(p => (p.RefKind == RefKind.None ? "" : "ref_") + TypeSuffix(p.Type))) : n;
		// `ToRotation(Vector2D)` beside `ToRotationVector2D(double)`.
		return r != n && m.ContainingType.GetMembers().OfType<IMethodSymbol>().Any(o => o.MethodKind == MethodKind.Ordinary && Snake(o.Name) == r) ? r + "_" : r;
	}

	/// Methods that somewhere get one variable for two `ref` parameters. Their `ref` parameters are shared cells: what is written to one is seen in the other.
	HashSet<ISymbol> _aliased;
	public bool Aliased(IMethodSymbol m)
	{
		if (_aliased == null)
		{
			_aliased = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
			foreach (var tree in _c.SyntaxTrees)
				foreach (var c in tree.GetRoot().DescendantNodes().OfType<InvocationExpressionSyntax>())
				{
					var refs = c.ArgumentList.Arguments.Where(a => !a.RefKindKeyword.IsKind(SyntaxKind.None) && a.Expression is not DeclarationExpressionSyntax && a.Expression.ToString() != "_").Select(a => a.Expression.ToString()).ToList();
					if (refs.Count > 1 && refs.Distinct().Count() < refs.Count && _c.GetSemanticModel(tree).GetSymbolInfo(c).Symbol is IMethodSymbol t && IsSource(t)) _aliased.Add(t.OriginalDefinition);
				}
		}
		return m != null && _aliased.Contains((m.ReducedFrom ?? m).OriginalDefinition);
	}

	// ---- types ----

	static string Full(ITypeSymbol t) => t.ToDisplayString();
	public static bool IsSourceTile(ITypeSymbol t) => IsTile(t);
	static bool IsTile(ITypeSymbol t) => t != null && Full(t) == "Terraria.Tile";
	// The progress object is part of `Gen`, and the pass configuration is not used by the translated passes: neither is a parameter in Rust.
	// Nor are the free arguments shapes hand on to actions (`params object[] args`): no action reads them.
	/// The only `object[]` variable is made of texts.
	readonly Dictionary<SyntaxTree, SemanticModel> _models = new Dictionary<SyntaxTree, SemanticModel>();
	public SemanticModel Model(SyntaxTree t) => _models.TryGetValue(t, out var m) ? m : _models[t] = _c.GetSemanticModel(t);
	public static bool Dropped(ITypeSymbol t) => Full(t) is "Terraria.WorldBuilding.GenerationProgress" or "Terraria.IO.GameConfiguration" or "object[]" or "Microsoft.Xna.Framework.GameTime" || Facts.Play && t is INamedTypeSymbol { Name: "Func", TypeArguments: { Length: 4 } } sm && sm.TypeArguments[0].Name == "ItemSortingLayer";

	// ---- class families ----
	//
	// A base class and everything derived from it share one Rust object: the fields of all its classes that are used, and `kind`, the class it was made
	// as. So a conversion between them is nothing, and a virtual call is a `match` on the kind.

	/// In the running game: a player, an NPC, a projectile or an item, whichever it is (entity.rs).
	public static bool AnyEntity(ITypeSymbol t) => Facts.Outside != null && t != null && Full(t) is "Terraria.Entity" or "Terraria.IEntitySourceTarget";
	/// What such a value holds for an object of this class.
	public static string EntityKind(ITypeSymbol t) => Facts.Outside == null || t == null ? null : Full(t) switch { "Terraria.Player" => "player", "Terraria.NPC" => "npc", "Terraria.Projectile" => "projectile", "Terraria.WorldItem" => "world_item", "Terraria.Item" => "item", _ => null };
	/// `Terraria.Entity`: players, NPCs, projectiles and dropped items are classes of their own in Rust, each with the entity's fields.
	static bool IsEntity(ITypeSymbol t) => t != null && Full(t) == "Terraria.Entity";
	/// The base class in the source. `GenBase` has only static members, and a list as a base is a field (see `ListBase`).
	public static INamedTypeSymbol Base(INamedTypeSymbol t) => Facts.Outside != null && Helper(t.BaseType) ? t.BaseType.BaseType : t.BaseType != null && t.TypeKind == TypeKind.Class && IsSource(t.BaseType) && !t.BaseType.IsGenericType && !IsEntity(t.BaseType) && Full(t.BaseType) != "Terraria.WorldBuilding.GenBase" ? t.BaseType : t.TypeKind == TypeKind.Class ? (Facts.Outside != null ? t.AllInterfaces : t.Interfaces).FirstOrDefault(Marker) : Facts.Outside != null && t.TypeKind == TypeKind.Interface && Beside.TryGetValue(Full(t), out string of) ? t.ContainingAssembly.GetTypeByMetadataName(of) : null;
	/// `class TESomething : TileEntityType<TESomething>`: a generic class between that has no fields of its own.
	static bool Helper(INamedTypeSymbol b) => b != null && b.IsGenericType && IsSource(b) && b.BaseType.SpecialType != SpecialType.System_Object && !b.GetMembers().OfType<IFieldSymbol>().Any(f => !f.IsStatic && !f.IsConst);
	/// An interface without members: a base class like any other.
	public static bool Marker(INamedTypeSymbol t) => t.TypeKind == TypeKind.Interface && (Facts.Outside != null ? Families.Contains(Full(t)) : Full(t) == "Terraria.GameContent.Generation.Dungeon.Features.IDungeonFeature");
	/// In the running game: interfaces whose classes are one family, the interface its base class.
	static readonly HashSet<string> Families = new HashSet<string>
	{
		"Terraria.GameContent.DoorOpeningHelper.DoorAutoHandler", "Terraria.Physics.IBallContactListener", "Terraria.DataStructures.IEntitySource", "Terraria.GameContent.ObjectInteractions.ISmartInteractCandidate", "Terraria.GameContent.ObjectInteractions.ISmartInteractCandidateProvider", "Terraria.GameContent.ObjectInteractions.ISmartInteractBlockReasonProvider",
		"Terraria.GameContent.ItemDropRules.IItemDropRule", "Terraria.GameContent.ItemDropRules.IItemDropRuleCondition", "Terraria.GameContent.ItemDropRules.IItemDropRuleChainAttempt",
		"Terraria.GameContent.Bestiary.IBestiaryInfoElement", "Terraria.GameContent.Bestiary.IBestiaryUICollectionInfoProvider",
		"Terraria.GameContent.Personalities.IShopPersonalityTrait", "Terraria.GameContent.ITownNPCProfile", "Terraria.GameContent.Creative.ICreativePower",
	};
	/// Interfaces only some classes of such a family have: an object of that type is an object of the family.
	static readonly Dictionary<string, string> Beside = new[] { "IItemBestiaryInfoElement", "IPreferenceProviderElement", "IBestiaryPrioritizedElement", "IBestiaryBackgroundImagePathAndColorProvider", "IBestiaryBackgroundOverlayAndColorProvider", "IProvideSearchFilterString", "IUpdateBeforeSorting", "IBestiaryEntryDisplayIndex", "IFilterInfoProvider" }
		.Select(n => ("Terraria.GameContent.Bestiary." + n, "Terraria.GameContent.Bestiary.IBestiaryInfoElement"))
		.Append(("Terraria.GameContent.ItemDropRules.INestedItemDropRule", "Terraria.GameContent.ItemDropRules.IItemDropRule")).Append(("Terraria.GameContent.ItemDropRules.IProvideItemConditionDescription", "Terraria.GameContent.ItemDropRules.IItemDropRuleCondition"))
		.Append(("Terraria.GameContent.IPersistentPerWorldContent", "Terraria.GameContent.Creative.ICreativePower")).Append(("Terraria.GameContent.IPersistentPerPlayerContent", "Terraria.GameContent.Creative.ICreativePower")).Append(("Terraria.DataStructures.IFixLoadedData", "Terraria.DataStructures.TileEntity"))
		.ToDictionary(x => x.Item1, x => x.Item2);
	public static INamedTypeSymbol Root(INamedTypeSymbol t) { while (Base(t) is INamedTypeSymbol b) t = b; return t; }
	public static bool Is(INamedTypeSymbol t, INamedTypeSymbol of) { if (Facts.Outside != null && of.TypeKind == TypeKind.Interface && t.AllInterfaces.Contains(of, SymbolEqualityComparer.Default)) return true; for (; t != null; t = Base(t)) if (SymbolEqualityComparer.Default.Equals(t, of)) return true; return false; }
	HashSet<ISymbol> _bases;
	public bool InFamily(INamedTypeSymbol t)
	{
		if (_bases == null) { _bases = new HashSet<ISymbol>(SymbolEqualityComparer.Default); Bases(_c.Assembly.GlobalNamespace); }
		return Base(t) != null || _bases.Contains(t);
	}
	static bool IsOrDerives(INamedTypeSymbol t, INamedTypeSymbol of) { for (; t != null; t = t.BaseType) if (SymbolEqualityComparer.Default.Equals(t, of)) return true; return false; }
	static IEnumerable<INamedTypeSymbol> Derived(INamespaceOrTypeSymbol n, INamedTypeSymbol of) =>
		n.GetMembers().OfType<INamespaceOrTypeSymbol>().SelectMany(m => (m is INamedTypeSymbol { IsAbstract: false } t && !(Facts.Outside != null && Facts.Outside(t) && !Facts.IsSource(of)) && (Is(t, of) || Facts.IsSource(of) && IsOrDerives(t, of)) ? new[] { t } : new INamedTypeSymbol[0]).Concat(Derived(m, of)));
	void Bases(INamespaceOrTypeSymbol n)
	{
		foreach (var m in n.GetMembers().OfType<INamespaceOrTypeSymbol>()) { if (m is INamedTypeSymbol t && Base(t) is INamedTypeSymbol b) _bases.Add(b); Bases(m); }
	}
	/// `class Cluster : List<Block>`: the list type.
	public static INamedTypeSymbol ListBase(ITypeSymbol t) => t is INamedTypeSymbol n && n.TypeKind == TypeKind.Class && IsSource(n) && n.BaseType != null && IsList(n.BaseType) ? n.BaseType : null;
	/// Such a class without anything of its own is just the list.
	public static bool JustList(ITypeSymbol t) => ListBase(t) != null && t.GetMembers().All(m => m.IsStatic || m.IsImplicitlyDeclared);

	/// The classes of a family that are made, by the module of its root.
	readonly SortedDictionary<string, List<INamedTypeSymbol>> _made = new SortedDictionary<string, List<INamedTypeSymbol>>(StringComparer.Ordinal);
	readonly Dictionary<string, INamedTypeSymbol> _fieldOwner = new Dictionary<string, INamedTypeSymbol>();
	readonly List<IMethodSymbol> _virtuals = new List<IMethodSymbol>();
	string Made(INamedTypeSymbol t)
	{
		string m = Module(Root(t));
		if (!_made.TryGetValue(m, out var l)) _made[m] = l = new List<INamedTypeSymbol>();
		if (!l.Any(x => SymbolEqualityComparer.Default.Equals(x, t))) l.Add(t);
		return m + "::" + Kind(t);
	}
	string Kind(INamedTypeSymbol t) => "KIND_" + Module(t).ToUpperInvariant();

	/// The dispatcher of a virtual method. Which classes it has to know is settled when everything else is translated.
	public string Virtual(IMethodSymbol m, SyntaxNode at)
	{
		while (m.OverriddenMethod != null) m = m.OverriddenMethod;
		if (!IsSource(m)) throw new Unsupported(at, "the library's virtual method " + m.ToDisplayString());
		if (!_virtuals.Any(v => SymbolEqualityComparer.Default.Equals(v, m))) _virtuals.Add(m);
		return Module(m.ContainingType) + "::v_" + MethodName(m);
	}
	static readonly Dictionary<(ISymbol, ISymbol), IMethodSymbol> _implementation = new Dictionary<(ISymbol, ISymbol), IMethodSymbol>();
	static IMethodSymbol Implementation(INamedTypeSymbol t, IMethodSymbol of) => _implementation.TryGetValue((t, of), out var m) ? m : _implementation[(t, of)] = FindImplementation(t, of);
	static IMethodSymbol FindImplementation(INamedTypeSymbol t, IMethodSymbol of)
	{
		if (of.ContainingType.TypeKind == TypeKind.Interface)
		{
			if (t.FindImplementationForInterfaceMember(of) is not IMethodSymbol im) return null;
			while (im.OverriddenMethod != null) im = im.OverriddenMethod;
			return Implementation(t, im) ?? im;
		}
		for (; t != null; t = Base(t))
			foreach (var m in t.GetMembers().OfType<IMethodSymbol>())
				for (var o = m; o != null; o = o.OverriddenMethod) if (SymbolEqualityComparer.Default.Equals(o, of)) return m;
		return null;
	}
	IEnumerable<(INamedTypeSymbol t, IMethodSymbol m)> Implementations(IMethodSymbol v) => !_made.TryGetValue(Module(Root(v.ContainingType)), out var l) ? Enumerable.Empty<(INamedTypeSymbol, IMethodSymbol)>()
		: l.Where(t => Is(t, v.ContainingType)).Select(t => (t, Implementation(t, v))).ToList();
	readonly List<INamedTypeSymbol> _tests = new List<INamedTypeSymbol>();
	/// The function that says whether an object is of a class.
	public string Test(INamedTypeSymbol t)
	{
		if (!_tests.Any(x => SymbolEqualityComparer.Default.Equals(x, t))) _tests.Add(t);
		return Module(t) + "::is";
	}
	string DispatchTo(IMethodSymbol m, string call)
	{
		if (_playing && m.AssociatedSymbol is IPropertySymbol ap && IsAuto(ap)) return "this." + InstanceField(ap, ap.Type, null) + (m.MethodKind == MethodKind.PropertyGet ? ".get(),\n" : ".set(value),\n");
		if (!_playing) return Method(m, null) + call;
		try { return Method(m, null) + call; } catch (Unsupported) { return "cut(\"not translated: " + PlayName(m) + "\"),\n"; }
	}
	/// What the generic class between an entity and its base, `TileEntityType<T>`, puts in place of the base's method.
	string Between(INamedTypeSymbol t, IMethodSymbol v)
	{
		if (!Facts.Play || t.BaseType is not { IsGenericType: true, Name: "TileEntityType" } b || Implementation(t, v) is { } own && !SymbolEqualityComparer.Default.Equals(own.ContainingType, v.ContainingType)) return null;
		if (!b.GetMembers(v.Name).OfType<IMethodSymbol>().Any(m => m.IsOverride)) return null;
		// Its own number for the kind: `given::entity_id` has them, as RegisterAll gives them out.
		return v.Name switch { "GenerateInstance" => t.InstanceConstructors.All(c => c.IsImplicitlyDeclared) ? "{\nlet o_ = Ref::new(" + Module(Root(t)) + "::Object::default());\no_.kind.set(" + Module(Root(t)) + "::" + Kind(t) + ");\no_\n},\n" : Module(t) + "::new(g),\n", "RegisterTileEntityID" => "(),\n", _ => "cut(\"not translated: TileEntityType." + v.Name + "\"),\n" };
	}
	void Dispatchers()
	{
		foreach (var t in _tests)
		{
			string m = Module(Root(t)); var ks = _made.TryGetValue(m, out var l) ? l.Where(x => Is(x, t)).Select(x => m + "::" + Kind(x)).ToList() : new List<string>();
			_modules[Module(t)]["is"] = "/// Whether the object is a `" + CsName(t).Replace("Terraria.", "") + "`.\npub fn is(o: &" + Type(t, null) + ") -> bool {\n!o.is_null() && " + (ks.Count == 0 ? "false" : "matches!(o.kind.get(), " + string.Join(" | ", ks) + ")") + "\n}\n";
		}
		foreach (var v in _virtuals)
		{
			Header(v, null, out var ps, out string ret);
			string call = "(g, this" + string.Concat(v.Parameters.Where(p => !Dropped(p.Type)).Select(p => ", " + VarName(p))) + "),\n";
			_modules[Module(v.ContainingType)]["v_" + MethodName(v)] = "/// The virtual `" + CsName(v.ContainingType).Replace("Terraria.", "") + "." + v.Name + "`.\npub fn v_" + MethodName(v) + "<'a>(" + string.Join(", ", ps.Select(p => p.StartsWith("mut ") ? p.Substring(4) : p)) + ")" + ret + " {\nmatch this.kind.get() {\n"
				+ string.Concat(Implementations(v).Select(i => Module(Root(i.t)) + "::" + Kind(i.t) + " => " + (Between(i.t, v) ?? DispatchTo(i.m, call)))) + "_ => cut(\"" + v.ContainingType.Name + "." + v.Name + " of a class the generator does not make\"),\n}\n}\n";
		}
	}

	/// Whether objects of the class are set up by an `init` function that constructors of derived classes, or other constructors, call too.
	public bool HasInit(INamedTypeSymbol t) => InFamily(t) || t.InstanceConstructors.Any(c => c.DeclaringSyntaxReferences.Length == 1 && c.DeclaringSyntaxReferences[0].GetSyntax() is ConstructorDeclarationSyntax { Initializer: { } i } && i.IsKind(SyntaxKind.ThisConstructorInitializer));
	public string InitPath(IMethodSymbol ctor, SyntaxNode at) { string p = Method(ctor, at); int k = p.LastIndexOf("::new"); return p.Substring(0, k) + "::init" + p.Substring(k + 5); }
	/// What a constructor without `: base(...)` does first.
	public string BaseInit(INamedTypeSymbol t, string self, SyntaxNode at)
	{
		for (var b = Base(t); b != null; b = Base(b))
			if (b.InstanceConstructors.FirstOrDefault(c => c.Parameters.Length == 0) is IMethodSymbol c && !c.IsImplicitlyDeclared) return InitPath(c, at) + "(g, " + self + ");\n";
		return "";
	}

	public static string Prim(ITypeSymbol t)
	{
		if (t.TypeKind == TypeKind.Enum) t = ((INamedTypeSymbol)t).EnumUnderlyingType;
		switch (t.SpecialType)
		{
			case SpecialType.System_Boolean: return "bool"; case SpecialType.System_Byte: return "u8"; case SpecialType.System_SByte: return "i8";
			case SpecialType.System_Int16: return "i16"; case SpecialType.System_UInt16: return "u16"; case SpecialType.System_Char: return "u16";
			case SpecialType.System_Int32: return "i32"; case SpecialType.System_UInt32: return "u32"; case SpecialType.System_Int64: return "i64";
			case SpecialType.System_UInt64: return "u64"; case SpecialType.System_Single: return "f32"; case SpecialType.System_Double: return "f64";
		}
		return null;
	}

	static readonly Dictionary<string, string> ExternStructs = new Dictionary<string, string>
	{
		["System.DateTime"] = "()", ["ReLogic.Utilities.Vector2D"] = "Vector2D", ["ReLogic.Utilities.SlotId"] = "SlotId", ["Microsoft.Xna.Framework.Rectangle"] = "Rectangle", ["Microsoft.Xna.Framework.Point"] = "Point", ["Microsoft.Xna.Framework.Vector2"] = "Vector2", ["Microsoft.Xna.Framework.Vector4"] = "Vector4",
		["Microsoft.Xna.Framework.Vector3"] = "Vector3", ["Microsoft.Xna.Framework.Color"] = "Color", ["System.TimeSpan"] = "TimeSpan", ["Microsoft.Xna.Framework.Matrix"] = "Turn", ["Terraria.Graphics.FinalFractalHelper.FinalFractalProfile"] = "crate::effects::Fractal",
	};

	public static bool IsSequence(ITypeSymbol t) => t is INamedTypeSymbol n && n.IsGenericType && Full(n.OriginalDefinition) == "System.Collections.Generic.IEnumerable<T>";
	/// `Terraria.Ref<T>`: an object that holds one value.
	public static bool IsBox(ITypeSymbol t) => t is INamedTypeSymbol n && n.IsGenericType && Full(n.OriginalDefinition) == "Terraria.Ref<T>";
	public static bool IsList(ITypeSymbol t) => t is INamedTypeSymbol n && n.IsGenericType && Full(n.OriginalDefinition) is "System.Collections.Generic.List<T>" or "System.Collections.ObjectModel.ReadOnlyCollection<T>" or "System.Collections.Generic.ICollection<T>";
	/// `Tuple<A, B>`: an object whose two values never change.
	public static bool IsPair(ITypeSymbol t) => t is INamedTypeSymbol { IsGenericType: true, TypeArguments: { Length: 2 } } n && Full(n.OriginalDefinition) == "System.Tuple<T1, T2>";
	public static bool IsTriple(ITypeSymbol t) => t is INamedTypeSymbol { IsGenericType: true, TypeArguments: { Length: 3 } } n && Full(n.OriginalDefinition) == "System.Tuple<T1, T2, T3>";
	public static bool IsEnumerator(ITypeSymbol t) => t is INamedTypeSymbol { Name: "Enumerator" } n && n.ContainingType != null && IsList(n.ContainingType);
	public static bool IsKeyValue(ITypeSymbol t) => t is INamedTypeSymbol { IsGenericType: true } n && Full(n.OriginalDefinition) == "System.Collections.Generic.KeyValuePair<TKey, TValue>";
	static bool IsNullable(ITypeSymbol t) => t.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T;
	public static bool IsSource(ISymbol s) => s.DeclaringSyntaxReferences.Length > 0;

	public string Type(ITypeSymbol t, SyntaxNode at)
	{
		string p = Prim(t);
		if (p != null) return p;
		// `coatingColors`: only the number of them counts.
		if (Facts.Outside == null && Full(t) == "System.Collections.Generic.List<Microsoft.Xna.Framework.Color>") return "i32";
		if (AnyEntity(t)) return "Entity";
		if (Facts.IsText(t)) return "Str";
		if (Facts.Play && Full(t) == "object[]") return "Arr<Str>";
		if (Facts.IsAny(t)) return "Any";
		if (Facts.Play && t is INamedTypeSymbol { Name: "ArraySegment", TypeArguments: { Length: 1 } } sg) return "Segment<" + Type(sg.TypeArguments[0], at) + ">";
		if (Full(t) == "Terraria.GameContent.UI.NewCraftingUI.RecipeFilter") return "crate::given::Station";
		if (Full(t) == "Terraria.Graphics.FinalFractalHelper.FinalFractalProfile") return "crate::effects::Fractal";
		if (Facts.IsCut(t) || Facts.Play && Full(t) == "Terraria.Main") return "Cut";
		if (Facts.IsSource(t)) return "Source";
		if (Facts.IsStream(t)) return "Stream";
		if (Facts.Play && t.ToDisplayString() == "System.Exception") return "Cut";
		if (Facts.RoomFeedback(t)) return "Option<bool>";
		if (Facts.Scribble(t)) return t.Name == "BitSet2D" ? "BitSet2D" : "Stack<Point>";
		if (Facts.Outside != null && Full(t) == "System.Guid") return "Guid";
		if (t.SpecialType == SpecialType.System_String) return "Str";
		if (Full(t) == "Terraria.Utilities.UnifiedRandom") return "Ref<Rand>";
		if (t is IArrayTypeSymbol a) { if (a.Rank > 3) throw new Unsupported(at, "an array with " + a.Rank + " dimensions"); return (a.Rank == 3 ? "Arr3<" : a.Rank == 2 ? "Arr2<" : "Arr<") + Type(a.ElementType, at) + ">"; }
		if (t is INamedTypeSymbol col && col.IsGenericType && Full(col.OriginalDefinition) == "System.Collections.Generic.HashSet<T>") return "Set<" + Type(col.TypeArguments[0], at) + ">";
		if (t is INamedTypeSymbol dst && dst.IsGenericType && Full(dst.OriginalDefinition) == "Terraria.DataStructures.DoubleStack<T1>") return "DoubleStack<" + Type(dst.TypeArguments[0], at) + ">";
		if (t is INamedTypeSymbol que && que.IsGenericType && Full(que.OriginalDefinition) == "System.Collections.Generic.Queue<T>") return "Queue<" + Type(que.TypeArguments[0], at) + ">";
		if (t is INamedTypeSymbol dic && dic.IsGenericType && Full(dic.OriginalDefinition) is "System.Collections.Generic.Dictionary<TKey, TValue>" or "System.Collections.Concurrent.ConcurrentDictionary<TKey, TValue>") return "Map<" + Type(dic.TypeArguments[0], at) + ", " + Type(dic.TypeArguments[1], at) + ">";
		if (t is INamedTypeSymbol del && del.TypeKind == TypeKind.Delegate) return "Fun<" + Signature(del, at) + ">";
		if (IsBox(t)) return "Ref<Boxed<" + Type(((INamedTypeSymbol)t).TypeArguments[0], at) + ">>";
		if (IsPair(t)) return "Ref<Pair<" + string.Join(", ", ((INamedTypeSymbol)t).TypeArguments.Select(x => Type(x, at))) + ">>";
		if (IsTriple(t)) return "Ref<Triple<" + string.Join(", ", ((INamedTypeSymbol)t).TypeArguments.Select(x => Type(x, at))) + ">>";
		if (IsKeyValue(t)) return "KeyValue<" + string.Join(", ", ((INamedTypeSymbol)t).TypeArguments.Select(x => Type(x, at))) + ">";
		if (IsEnumerator(t)) return "Enumerator<" + Type(t.ContainingType.TypeArguments[0], at) + ">";
		if (IsNullable(t)) return "Option<" + Type(((INamedTypeSymbol)t).TypeArguments[0], at) + ">";
		if (IsList(t) || IsSequence(t)) return "List<" + Type(((INamedTypeSymbol)t).TypeArguments[0], at) + ">";
		if (JustList(t)) return Type(ListBase(t), at);
		if (IsTile(t)) return "TileRef<'a>";
		if (Facts.Outside != null && Full(t) == "System.DateTime") return "DateTime";
		if (ExternStructs.TryGetValue(Full(t), out string e)) return e;
		if (t is INamedTypeSymbol n && !n.IsGenericType && IsSource(n))
		{
			if (n.TypeKind == TypeKind.Struct) return Struct(n, at);
			if (n.TypeKind == TypeKind.Class && !n.IsStatic || Marker(Root(n)) || Facts.Outside != null && Beside.ContainsKey(Full(n)))
			{
				var top = Root(n);
				if (IsEntity(top)) throw new Unsupported(at, "an entity of any kind");
				if (!Marker(top) && !IsEntity(top.BaseType) && top.BaseType.SpecialType != SpecialType.System_Object && ListBase(top) == null && Full(top.BaseType) != "Terraria.WorldBuilding.GenBase") throw new Unsupported(at, "the class " + Full(n) + " has the base class " + Full(top.BaseType));
				string m = Module(top);
				if (!_classFields.ContainsKey(m))
				{
					_classFields[m] = new SortedDictionary<string, (string, string)>(StringComparer.Ordinal);
					if (Facts.Outside != null) { NewClasses.Enqueue(top); return "Ref<" + m + "::Object>"; }
					if (ListBase(top) is INamedTypeSymbol lb) _classFields[m]["base_"] = ("the list", Type(lb, at));
					// The dungeon styles are made when the game starts: they come with the state, each as its own class.
					if (Full(top) == "Terraria.GameContent.Generation.Dungeon.DungeonGenerationStyleData") foreach (var dt in Derived(_c.Assembly.GlobalNamespace, top).ToList()) Made(dt);
					// An item is what `terraria_rs` says it is: its record has every plain field.
					if (Full(top) == "Terraria.Item") foreach (var pf in top.GetMembers().OfType<IFieldSymbol>().Where(x => !x.IsStatic && !x.IsConst && !x.IsReadOnly && x.AssociatedSymbol == null && Prim(x.Type) != null)) _itemRecord.Add(InstanceField(pf, pf.Type, at));
				}
				return "Ref<" + m + "::Object>";
			}
		}
		throw new Unsupported(at, "the type " + Full(t));
	}

	/// A delegate type as a Rust function type.
	string Signature(INamedTypeSymbol d, SyntaxNode at)
	{
		var m = d.DelegateInvokeMethod;
		return "dyn for<'x> Fn(" + string.Join(", ", new[] { "&'x Gen" }.Concat(m.Parameters.Where(p => !Dropped(p.Type)).Select(p => (p.RefKind == RefKind.None ? "" : "&mut ") + Type(p.Type, at)))).Replace("'a", "'x") + ")" + (m.ReturnsVoid ? "" : " -> " + Type(m.ReturnType, at).Replace("'a", "'x"));
	}

	// ---- the state of the running game (GameState) ----
	public readonly Queue<INamedTypeSymbol> NewClasses = new Queue<INamedTypeSymbol>();
	/// The fields the Rust state leaves out: C# name and reason.
	public readonly SortedDictionary<string, string> Left = new SortedDictionary<string, string>(StringComparer.Ordinal);
	public void WholeClass(INamedTypeSymbol top)
	{
		if (Full(top) == "Terraria.Item") foreach (var pf in top.GetMembers().OfType<IFieldSymbol>().Where(x => !x.IsStatic && !x.IsConst && !x.IsReadOnly && x.AssociatedSymbol == null && Prim(x.Type) != null)) _itemRecord.Add(InstanceField(pf, pf.Type, null));
		var family = InFamily(top) ? Derived(_c.Assembly.GlobalNamespace, top).ToList() : new List<INamedTypeSymbol>();
		foreach (var t in family.Where(t => !t.IsAbstract)) Made(t);
		if (IsEntity(top.BaseType))
			foreach (var f in top.BaseType.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic && !f.IsConst)) Keep(f, () => _classFields[Module(top)][MemberName(f)] = (f.Name, Type(f.Type, null)));
		// `Derived` gives the classes that can be made; the abstract ones between them and the root have fields too.
		foreach (var t in family.SelectMany(Up).Append(top).Distinct<INamedTypeSymbol>(SymbolEqualityComparer.Default).ToList())
		{
			if (!SymbolEqualityComparer.Default.Equals(t, top)) Events(t);
			foreach (var f in t.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic && !f.IsConst)) Keep(f, () => InstanceField(f.AssociatedSymbol ?? f, f.Type, null));
		}
		Events(top);
		// What a base class leaves out, its derived classes leave out: a state file names only the object's own class.
		foreach (var t in family.Append(top).Distinct<INamedTypeSymbol>(SymbolEqualityComparer.Default))
			for (var b = t.BaseType; b != null && IsSource(b); b = b.BaseType)
				foreach (var m in b.GetMembers().Where(m => !m.IsStatic && m is IFieldSymbol or IEventSymbol))
				{
					string n = "." + ((m as IFieldSymbol)?.AssociatedSymbol ?? m).Name;
					if (Left.TryGetValue(CsName(b) + n, out string why)) Left[CsName(t) + n] = why;
				}
	}
	static IEnumerable<INamedTypeSymbol> Up(INamedTypeSymbol t) { for (; t != null; t = Base(t)) yield return t; }
	/// An event the state holds: a field with a delegate.
	public static bool KeptEvent(IEventSymbol e) => Facts.Outside != null && !e.IsStatic && Full(e.ContainingType) == "Terraria.GameContent.Bestiary.NPCStatsReportInfoElement";
	void Events(INamedTypeSymbol t)
	{
		foreach (var e in t.GetMembers().OfType<IEventSymbol>().Where(e => !e.IsAbstract)) if (KeptEvent(e)) InstanceField(e, e.Type, null); else Left[CsName(t) + "." + e.Name] = "an event";
	}
	public void WholeStatics(INamedTypeSymbol t)
	{
		Events(t);
		foreach (var f in t.GetMembers().OfType<IFieldSymbol>().Where(f => f.IsStatic && !f.IsConst && f.Name != "TraceSamples" /* our own switch in the decompile */)) Keep(f, () => StaticField(f.AssociatedSymbol ?? f, f.Type, null));
	}
	void Keep(IFieldSymbol f, Action keep)
	{
		string name = CsName(f.ContainingType) + "." + (f.AssociatedSymbol ?? f).Name;
		if (f.Name != "specializedConditions" && !Hooks(f.ContainingType) && HoldsDelegate(f.Type) && !Hooks(f.Type) || f.Type is INamedTypeSymbol { IsGenericType: true } g && g.TypeArguments.Any(HoldsDelegate)) { Left[name] = "a delegate"; return; }
		if (f.ContainingType.Name == "MessageBuffer" && f.Name is not ("broadcast" or "whoAmI" or "spamCount" or "maxSpam" or "_temporaryProjectileAI" or "_temporaryNPCAI")) { Left[name] = "the bytes on their way"; return; }
		if (f.Name == "_nextTimeWeCanPush") { Left[name] = "the clock: when a client sends its slider again"; return; }
		if (f.Type.ToDisplayString() == "System.Exception") { Left[name] = "the type System.Exception"; return; }
		if (name is "Terraria.Mount._mountSpecificData" or "Terraria.Dust.customData" or "Terraria.Projectile.customHitbox") { Facts.KeepingAny = true; try { keep(); } finally { Facts.KeepingAny = false; } return; }
		if (name != "Terraria.GameContent.OneTimeDialogue.ChatText" && Facts.IsCut(f.Type) || Facts.IsStream(f.Type)) { Left[name] = "outside: " + Full(f.Type); return; }
		try { keep(); } catch (Unsupported e) { Left[name] = e.Message.StartsWith("?: ") ? e.Message.Substring(3) : e.Message; }
	}
	public (int classes, int structs, int fields, int statics) Counts => (_classFields.Count, _structs.Count, _classFields.Sum(c => c.Value.Count), _statics.Sum(c => c.Value.Count));

	string Struct(INamedTypeSymbol n, SyntaxNode at)
	{
		string m = Module(n);
		if (_structs.ContainsKey(m)) return m + "::Struct";
		_structs[m] = "";
		if (Facts.Outside != null) foreach (var f in n.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic && !f.IsConst)) Keep(f, () => Type(f.Type, at));
		var fs = n.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic && !f.IsConst && !(Facts.Outside != null && Left.ContainsKey(CsName(n) + "." + (f.AssociatedSymbol ?? f).Name))).Select(f => (name: MemberName(f.AssociatedSymbol ?? f), cs: (f.AssociatedSymbol ?? f).Name, ty: Facts.Outside != null && IsTile(f.Type) ? "HeldTile" : Type(f.Type, at))).ToList();
		if (fs.Any(f => f.ty.Contains("'a"))) throw new Unsupported(at, "a struct that holds a tile");
		string hash = fs.Any(f => f.ty is "f32" or "f64" || !IsPlain(f.ty)) ? "" : ", Eq, Hash";
		string copy = n.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic && !f.IsConst).All(f => IsCopy(f.Type)) ? ", Copy" : "";
		_structs[m] = "/// `" + CsName(n) + "`.\n#[derive(Clone" + copy + ", Default, Debug, PartialEq" + hash + ")]\npub struct Struct {\n" + string.Concat(fs.Select(f => $"pub {f.name}: {f.ty},\n")) + "}\ncrate::struct_val!(Struct { "
			+ string.Join(", ", fs.Select(f => f.name + " = \"" + f.cs + "\"")) + " });\n";
		return m + "::Struct";
	}

	static bool IsPlain(string ty) => ty is "bool" or "u8" or "i8" or "u16" or "i16" or "u32" or "i32" or "u64" or "i64" or "Point";

	public static bool IsCopy(ITypeSymbol t) => t.Name != "ArraySegment" && (Prim(t) != null || IsTile(t) || Facts.IsCut(t) || (t.IsValueType && !IsNullable(t) && IsSource(t) && t.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic && !f.IsConst).All(f => IsCopy(f.Type))) || (t.IsValueType && !IsSource(t) && !IsNullable(t)) || (IsNullable(t) && IsCopy(((INamedTypeSymbol)t).TypeArguments[0])));

	readonly HashSet<string> _itemRecord = new HashSet<string>();
	/// The static fields `crate::given::new_npc` uses.
	public void NpcSlots(SyntaxNode at)
	{
		foreach (var (c, n) in new[] { ("Terraria.NPC", "spawnSlotProtected"), ("Terraria.Main", "getGoodWorld") })
		{
			var f = _c.GetTypeByMetadataName(c).GetMembers(n).OfType<IFieldSymbol>().Single();
			StaticField(f, f.Type, at);
		}
	}
	/// The static fields `crate::items` reads.
	public void ItemTables(SyntaxNode at)
	{
		foreach (var (c, n) in new[] { ("Terraria.Main", "projHook"), ("Terraria.Main", "remixWorld"), ("Terraria.Main", "getGoodWorld"), ("Terraria.Main", "skyblockWorld"), ("Terraria.Main", "infectedSeed"), ("Terraria.ID.ItemID+Sets", "IsAMaterial") })
		{
			var f = _c.GetTypeByMetadataName(c).GetMembers(n).OfType<IFieldSymbol>().Single();
			StaticField(f, f.Type, at);
		}
	}

	void NotLeftOut(ISymbol f, SyntaxNode at) { if (Facts.Play && !f.IsStatic && Full(f.ContainingType) == "Terraria.Main" && f.Name is not ("ChumBucketProjectileHelper" or "SpelunkerProjectileHelper" or "shop" or "_achievements" or "DiscoStyle")) throw new Unsupported(at, "a field of the window"); if (_playing && f.ContainingType.IsValueType && !IsTile(f.ContainingType) && IsSource(f.ContainingType) && !f.IsStatic) Struct(f.ContainingType, at); if (Facts.Play && _playing && Left.TryGetValue(CsName(f.ContainingType) + "." + f.Name, out string why)) throw new Unsupported(at, "a field the state leaves out (" + why + ")"); }
	public string StaticField(ISymbol f, ITypeSymbol type, SyntaxNode at)
	{
		NotLeftOut(f, at);
		string ty = Type(type, at);
		if (ty.Contains("'a")) throw new Unsupported(at, "a static field that holds a tile");
		string m = Module(f.ContainingType), n = MemberName(f);
		if (!_statics.TryGetValue(m, out var d)) _statics[m] = d = new SortedDictionary<string, (string, string)>(StringComparer.Ordinal);
		d[n] = (CsName(f.ContainingType) + "." + f.Name, ty);
		if (Facts.Outside == null && HoldsDelegate(type) && _inits.TryAdd("g." + m + "." + n, null))
		{
			if (!(f.DeclaringSyntaxReferences[0].GetSyntax() is VariableDeclaratorSyntax v && v.Initializer != null)) throw new Unsupported(at, "a static field with a delegate and no initializer");
			_inits["g." + m + "." + n] = new Emit(this, null).Value(((IFieldInitializerOperation)_c.GetSemanticModel(v.SyntaxTree).GetOperation(v.Initializer)).Value);
		}
		return "g." + m + "." + n;
	}

	/// Static fields with delegates: the dump cannot hold those, so they get their declared value. Set in Gen::new, not compared.
	readonly SortedDictionary<string, string> _inits = new SortedDictionary<string, string>(StringComparer.Ordinal);
	/// The hooks of the tile object table, the effects of armour sets and mounts: their methods are kept by name, as the state files have them.
	static bool Hooks(ITypeSymbol t) => Facts.Outside != null && Full(t) is "Terraria.GetItemSettings" or "Terraria.Player.SpecialToolUsageSettings" or "Terraria.Modules.TilePlacementHooksModule" or "Terraria.DataStructures.PlacementHook" or "Terraria.DataStructures.ArmorSetBonus" or "Terraria.DataStructures.ArmorSetBonus.Builder" or "Terraria.Mount.MountDelegatesData" or "Terraria.GameContent.Bestiary.NPCStatsReportInfoElement" or "Terraria.GameContent.FishDropRules.AFishDropRulePopulator.DelegateFishingCondition" or "Terraria.GameContent.FishDropRules.AFishDropRulePopulator.DelegateFishingRarityCondition" or "Terraria.GameContent.ConditionalDialogue" or "Terraria.WorldGen.GrowTreeSettings" or "Terraria.WorldGen.CheckTreeSettings";
	/// Methods that stand in such a hook: C# name, delegate type, Rust path.
	public readonly SortedDictionary<string, (string type, string path)> HookMethods = new SortedDictionary<string, (string, string)>(StringComparer.Ordinal);
	static bool HoldsDelegate(ITypeSymbol t) => t.TypeKind == TypeKind.Delegate || (t.IsValueType && Prim(t) == null && IsSource(t) && t.GetMembers().OfType<IFieldSymbol>().Any(f => !f.IsStatic && HoldsDelegate(f.Type)));

	public string InstanceField(ISymbol f, ITypeSymbol type, SyntaxNode at)
	{
		string n = MemberName(f);
		if (IsBox(f.ContainingType)) return n;
		NotLeftOut(f, at);
		if (IsTile(f.ContainingType) || f.ContainingType.IsValueType || IsEntity(f.ContainingType)) return n;
		string ty = IsTile(type) ? "HeldTile" : Type(type, at);
		if (ty.Contains("'a")) throw new Unsupported(at, "a class field that holds a tile");
		Type(f.ContainingType, at);
		var root = Root(f.ContainingType);
		if (!SymbolEqualityComparer.Default.Equals(root, f.ContainingType)) n = Module(f.ContainingType) + "_" + n;
		_classFields[Module(root)][n] = (f.Name, ty);
		_fieldOwner[Module(root) + "." + n] = f.ContainingType;
		return n;
	}

	public static bool IsAuto(IPropertySymbol p) => p.ContainingType.GetMembers().OfType<IFieldSymbol>().Any(f => SymbolEqualityComparer.Default.Equals(f.AssociatedSymbol, p));

	/// The Rust path of a translated method; the method joins the queue.
	public string Method(IMethodSymbol m, SyntaxNode at, INamedTypeSymbol self = null)
	{
		m = (m.ReducedFrom ?? m).OriginalDefinition;
		if (_playing) return PlayMethod(m, at, self);
		if (!IsSource(m)) throw new Unsupported(at, "the library method " + m.ToDisplayString());
		if (m.IsGenericMethod || m.ContainingType.IsGenericType) throw new Unsupported(at, "the generic method " + m.ToDisplayString());
		if (m.IsAbstract) throw new Unsupported(at, "the abstract method " + m.ToDisplayString());
		if (_seen.Add(m)) _queue.Enqueue(m);
		return Module(m.ContainingType) + "::" + MethodName(m);
	}

	// ---- the running game (plan 75, 15b-1) ----
	//
	// The methods of play.txt with everything they reach, written beside the state's definitions. What the translator does not know, and what belongs
	// to a later step, is a stop: `cut("name")` ends the run with the name of what is missing. `stops.txt` lists them.
	bool _playing;
	/// The class `this` has in a method of `Entity`: such a method is written once for each of the four kinds of entity.
	public INamedTypeSymbol Self;
	public readonly SortedDictionary<string, string> Stops = new SortedDictionary<string, string>(StringComparer.Ordinal);
	readonly Dictionary<string, (IMethodSymbol m, INamedTypeSymbol self)> _played = new Dictionary<string, (IMethodSymbol, INamedTypeSymbol)>();
	readonly Queue<string> _toPlay = new Queue<string>();
	readonly SortedDictionary<string, string> _anyEntity = new SortedDictionary<string, string>(StringComparer.Ordinal);
	public static bool OfEntity(IMethodSymbol m) => Facts.Play && !m.IsStatic && m.MethodKind != MethodKind.Constructor && IsEntity(m.ContainingType);
	public static bool KindOfEntity(ITypeSymbol t) => Facts.Play && t is INamedTypeSymbol n && IsEntity(n.BaseType);
	/// What a virtual method is for one of the four kinds.
	public static IMethodSymbol EntityMethod(INamedTypeSymbol kind, IMethodSymbol of)
	{
		while (of.OverriddenMethod != null) of = of.OverriddenMethod;
		return Implementation(kind, of) ?? of;
	}
	public static string PlayName(IMethodSymbol m) => m.ContainingType.ToDisplayString() + "." + (m.MethodKind == MethodKind.Constructor ? "new" : m.Name);
	string PlayMethod(IMethodSymbol m, SyntaxNode at, INamedTypeSymbol self)
	{
		if (!IsSource(m)) throw new Unsupported(at, "the library method " + m.ToDisplayString());
		if (m.IsGenericMethod || m.ContainingType.IsGenericType) throw new Unsupported(at, "the generic method " + m.ToDisplayString());
		if (m.IsAbstract) throw new Unsupported(at, "the abstract method " + m.ToDisplayString());
		if (OfEntity(m) && AnyEntity(self))
		{
			// One function for each kind, and one that asks which it is.
			string any = "any_entity::entity_" + MethodName(m);
			if (_anyEntity.ContainsKey(any)) return any;
			_anyEntity[any] = "";
			var before = Self; Self = self; List<string> ps; string ret;
			try { Header(m, at, out ps, out ret); } finally { Self = before; }
			string call = string.Concat(m.Parameters.Where(p => !Dropped(p.Type)).Select(p => ", " + VarName(p))), arms = "";
			foreach (string k in new[] { "Player", "NPC", "Projectile", "WorldItem" })
			{
				var kind = _c.GetTypeByMetadataName("Terraria." + k); var real = m.IsVirtual || m.IsOverride ? EntityMethod(kind, m) : m;
				arms += "Entity::" + k + "(o_) => " + PlayMethod(real, at, kind) + "(g, o_" + call + "),\n";
			}
			_anyEntity[any] = "/// `Entity." + m.Name + "` of whichever entity it is.\npub fn entity_" + MethodName(m) + "<'a>(" + string.Join(", ", ps.Select(p => p.StartsWith("mut ") ? p.Substring(4) : p)) + ")" + ret + " {\nmatch this {\n" + arms + "_ => throw(\"NullReferenceException\"),\n}\n}\n";
			return any;
		}
		if (OfEntity(m)) { if (!KindOfEntity(self)) throw new Unsupported(at, "an entity of any kind"); } else self = null;
		string path = self == null ? Module(m.ContainingType) + "::" + MethodName(m) : Module(self) + "::entity_" + MethodName(m);
		if (_played.ContainsKey(path)) return path;
		var was = Self; Self = self;
		try { Header(m, at, out _, out _); } finally { Self = was; }
		_played[path] = (m, self); _toPlay.Enqueue(path);
		return path;
	}
	/// The classes of the state that have something to do when they start, and what of it is not translated (field or class, reason).
	public readonly List<INamedTypeSymbol> Starting = new List<INamedTypeSymbol>();
	public readonly SortedDictionary<string, string> Unstarted = new SortedDictionary<string, string>(StringComparer.Ordinal);
	readonly List<(string clr, string module)> _starts = new List<(string, string)>();
	readonly Dictionary<ISymbol, (HashSet<INamedTypeSymbol> classes, HashSet<IMethodSymbol> calls)> _touches = new Dictionary<ISymbol, (HashSet<INamedTypeSymbol>, HashSet<IMethodSymbol>)>(SymbolEqualityComparer.Default);
	/// What an operation uses itself: classes by their static fields, and the methods of the game it calls.
	(HashSet<INamedTypeSymbol> classes, HashSet<IMethodSymbol> calls) Touched(IEnumerable<IOperation> ops)
	{
		var classes = new HashSet<INamedTypeSymbol>(SymbolEqualityComparer.Default); var calls = new HashSet<IMethodSymbol>(SymbolEqualityComparer.Default);
		foreach (var o in ops.Where(o => o != null).SelectMany(o => o.DescendantsAndSelf()))
		{
			if (o is IFieldReferenceOperation { Field: { IsStatic: true, IsConst: false } f } && IsSource(f.ContainingType)) classes.Add(f.ContainingType);
			var used = o is IInvocationOperation i ? new[] { i.TargetMethod } : o is IObjectCreationOperation n ? new[] { n.Constructor } : o is IPropertyReferenceOperation p ? new[] { p.Property.GetMethod, p.Property.SetMethod } : o is IMethodReferenceOperation mr ? new[] { mr.Method } : null;
			foreach (var m in used ?? Array.Empty<IMethodSymbol>()) if (m != null && IsSource(m.ContainingType)) { calls.Add(m.OriginalDefinition); if (m.IsStatic) classes.Add(m.ContainingType.OriginalDefinition); }
		}
		return (classes, calls);
	}
	/// The same for a method, with the field initializers of the class a constructor makes.
	(HashSet<INamedTypeSymbol> classes, HashSet<IMethodSymbol> calls) TouchedBy(IMethodSymbol m)
	{
		if (_touches.TryGetValue(m, out var r)) return r;
		var ops = m.DeclaringSyntaxReferences.Select(s => s.GetSyntax()).Where(s => s is not TypeDeclarationSyntax).Select(s => _c.GetSemanticModel(s.SyntaxTree).GetOperation(s)).ToList();
		if (m.MethodKind == MethodKind.Constructor && !m.IsStatic)
			for (var b = m.ContainingType; b != null && IsSource(b); b = b.BaseType) ops.AddRange(b.GetMembers().Where(x => !x.IsStatic).Select(StartValue));
		return _touches[m] = Touched(ops);
	}
	/// Every class an operation needs started, through all the methods it calls.
	List<INamedTypeSymbol> Needs(IOperation op)
	{
		var (first, todo) = Touched(new[] { op }); var classes = new HashSet<INamedTypeSymbol>(first, SymbolEqualityComparer.Default);
		var seen = new HashSet<IMethodSymbol>(todo, SymbolEqualityComparer.Default); var q = new Queue<IMethodSymbol>(todo);
		while (q.Count > 0) { var (c, m) = TouchedBy(q.Dequeue()); classes.UnionWith(c); foreach (var x in m) if (seen.Add(x)) q.Enqueue(x); }
		return classes.Where(c => Starting.Contains(c, SymbolEqualityComparer.Default)).OrderBy(c => c.ToDisplayString(), StringComparer.Ordinal).ToList();
	}
	IOperation StartValue(ISymbol m)
	{
		foreach (var r in m.IsImplicitlyDeclared ? Enumerable.Empty<SyntaxReference>() : m.DeclaringSyntaxReferences)
		{
			var init = r.GetSyntax() is VariableDeclaratorSyntax v ? v.Initializer : r.GetSyntax() is PropertyDeclarationSyntax p ? p.Initializer : null;
			if (init != null) return (_c.GetSemanticModel(init.SyntaxTree).GetOperation(init) as ISymbolInitializerOperation)?.Value;
		}
		return null;
	}
	/// Plan 75, 15b-2a. `class_start(g)`: what C# does when a class is first used, the values of its static fields in the order of the text and then
	/// its static constructor. The classes a value needs are started right before it, as C# would on the way; a circle ends at a class under way.
	void Start(INamedTypeSymbol t)
	{
		string mod = Module(t), b = "", clr = CsName(t);
		string Needed(IOperation op) => string.Concat(Needs(op).Where(c => !SymbolEqualityComparer.Default.Equals(c, t)).Select(c => Module(c) + "::class_start(g);\n"));
		foreach (var m in t.GetMembers().Where(m => m.IsStatic && m is IFieldSymbol { IsConst: false } or IPropertySymbol))
		{
			string name = clr + "." + m.Name;
			if (!m.IsStatic || Left.ContainsKey(name) || StartValue(m) is not IOperation op) continue;
			try { string at = StaticField(m, (m as IFieldSymbol)?.Type ?? ((IPropertySymbol)m).Type, null), v = new Emit(this, null).Value(op); b += Needed(op) + "g.starting(\"" + name + "\", || " + at + ".set(" + v + "));\n"; }
			catch (Unsupported e) { Unstarted[name] = e.Message; }
		}
		var cctor = t.StaticConstructors.FirstOrDefault(c => !c.IsImplicitlyDeclared);
		if (cctor != null)
			try
			{
				string fn = Function(cctor);
				_modules[mod]["static_new"] = fn;
				b += Needed(_c.GetSemanticModel(cctor.DeclaringSyntaxReferences[0].SyntaxTree).GetOperation(cctor.DeclaringSyntaxReferences[0].GetSyntax())) + "g.starting(\"" + clr + "\", || static_new(g));\n";
			}
			catch (Unsupported e) { Unstarted[clr] = e.Message; }
		_modules[mod]["class_start"] = "/// What `" + clr + "` does when it is first used.\npub fn class_start<'a>(g: &'a Gen) {\nif !g.first_use(\"" + clr + "\") {\nreturn;\n}\n" + b + "}\n";
		_starts.Add((clr, mod));
	}
	public void Play(List<string> list)
	{
		_playing = true;
		foreach (string l in list.Where(l => l.StartsWith("later "))) Facts.Later.Add(l.Substring(6).Trim());
		foreach (string l in list.Where(l => l.StartsWith("skip "))) Facts.Skip.Add(l.Substring(5).Trim());
		foreach (string[] l in list.Where(l => l.StartsWith("mark ")).Select(l => l.Split(' '))) Facts.Marks[l[1]] = l[2];
		foreach (string l in list.Where(l => l.StartsWith("root ")))
		{
			string full = l.Substring(5).Trim(), cls = full.Substring(0, full.LastIndexOf('.')), pat = "^" + System.Text.RegularExpressions.Regex.Escape(full.Substring(cls.Length + 1)).Replace("\\*", ".*") + "$";
			var ms = _c.GetTypeByMetadataName(cls)?.GetMembers().OfType<IMethodSymbol>().Where(m => pat == "^new$" ? m.MethodKind == MethodKind.Constructor && m.Parameters.Length == 0 : (m.MethodKind == MethodKind.Ordinary || (pat.StartsWith("^get_") || pat.StartsWith("^set_")) && m.MethodKind is MethodKind.PropertyGet or MethodKind.PropertySet) && System.Text.RegularExpressions.Regex.IsMatch(m.Name, pat)).ToList();
			if (ms == null || ms.Count == 0) { Errors.Add("no method " + full); continue; }
			foreach (var m in ms) try { if (m.IsAbstract || m.IsVirtual && m.ContainingType.IsAbstract) Virtual(m, null); else Method(m, null); } catch (Unsupported e) { Stops[PlayName(m)] = e.Message; }
		}
		foreach (var t in Starting.ToList()) { if (!_modules.ContainsKey(Module(t))) _modules[Module(t)] = new SortedDictionary<string, string>(StringComparer.Ordinal); Start(t); }
		do
		{
			while (_toPlay.Count > 0)
			{
				string path = _toPlay.Dequeue(); var (m, self) = _played[path]; string mod = path.Substring(0, path.IndexOf(':')), fn;
				if (!_modules.ContainsKey(mod)) _modules[mod] = new SortedDictionary<string, string>(StringComparer.Ordinal);
				var clock = System.Diagnostics.Stopwatch.StartNew();
				Self = self;
				string why = Later(m) ? "later" : null;
				if (why == null) try { fn = Function(m); if (self != null) fn = fn.Replace("pub fn " + MethodName(m) + "<", "pub fn entity_" + MethodName(m) + "<"); goto done; } catch (Unsupported e) { why = e.Message; } catch (NullReferenceException) when (Module(m.ContainingType) == "host_write") { why = "a null at " + m.Name; }
				Stops[PlayName(m)] = why;
				Header(m, null, out var ps, out string ret);
				fn = "/// Not translated yet: `" + PlayName(m) + "`.\npub fn " + path.Substring(path.IndexOf("::") + 2) + "<'a>(" + string.Join(", ", ps.Select(p => p.StartsWith("mut ") ? p.Substring(4) : p)) + ")" + ret + " {\ncut(" + SymbolDisplay.FormatLiteral((why == "later" ? "later: " : "not translated: ") + PlayName(m), true) + ")\n}\n";
				if (m.MethodKind == MethodKind.Constructor && HasInit(m.ContainingType)) fn += "pub fn init" + MethodName(m).Substring(3) + "<'a>(" + string.Join(", ", ps.Take(1).Append("this: &" + Type(m.ContainingType, null)).Concat(ps.Skip(1)).Select(p => p.StartsWith("mut ") ? p.Substring(4) : p)) + ") {\ncut(\"not translated: " + PlayName(m) + "\")\n}\n";
			done:
				string own = path.Substring(path.IndexOf("::") + 2);
				if (_writtenBy.TryGetValue(mod + "::" + own, out var other) && !SymbolEqualityComparer.Default.Equals(other, m.OriginalDefinition)) throw new Exception("two methods are called " + mod + "::" + own + ": " + other + " and " + m);
				_writtenBy[mod + "::" + own] = m.OriginalDefinition;
				_modules[mod][own] = System.Text.RegularExpressions.Regex.Replace(fn, @"\bg\.rand\b", "g.rand()");
				MethodCount++;
				if (Environment.GetEnvironmentVariable("TIMES") != null) Console.Error.WriteLine("TIME " + clock.ElapsedMilliseconds + " " + path + " " + fn.Length);
			}
			Self = null;
			while (NewClasses.Count > 0) { _playing = false; WholeClass(NewClasses.Dequeue()); _playing = true; }
			foreach (var v in _virtuals.ToList()) foreach (var i in Implementations(v).Where(i => i.m.AssociatedSymbol is not IPropertySymbol ap || !IsAuto(ap))) try { Method(i.m, null); } catch (Unsupported e) { Stops[PlayName(i.m)] = e.Message; }
		} while (_toPlay.Count > 0 || NewClasses.Count > 0);
		Dispatchers();
		if (_anyEntity.Count > 0) { _modules["any_entity"] = new SortedDictionary<string, string>(StringComparer.Ordinal); foreach (var a in _anyEntity) _modules["any_entity"][a.Key.Substring(a.Key.IndexOf("::") + 2)] = a.Value; }
	}
	/// The static methods added to a static event. The tile entities add theirs in the order they are registered (crate::given::entity_id).
	public List<IMethodSymbol> Subscribers(IEventSymbol e, SyntaxNode at)
	{
		var r = new List<IMethodSymbol>();
		foreach (var tree in _c.SyntaxTrees.Where(t => t.GetText().ToString().Contains(e.Name + " += ")))
			foreach (var a in tree.GetRoot().DescendantNodes().OfType<AssignmentExpressionSyntax>().Where(a => a.IsKind(SyntaxKind.AddAssignmentExpression)))
				if (_c.GetSemanticModel(tree) is var sm && SymbolEqualityComparer.Default.Equals(sm.GetSymbolInfo(a.Left).Symbol, e))
					if (e.Name == "OnEnterWorld" && a.Right is LambdaExpressionSyntax) continue; else r.Add(sm.GetSymbolInfo(a.Right).Symbol is IMethodSymbol { IsStatic: true, MethodKind: MethodKind.Ordinary } m ? m : throw new Unsupported(at, "an event with other subscribers"));
		// In the order the program adds them (Main.Initialize): achievements, Lucy the Axe, the seed's messages. PlayerInput's only makes a client release its keys.
		var order = new List<string> { "TETrainingDummy", "TEItemFrame", "TELogicSensor", "PlayerInput", "AchievementsHelper", "LucyAxeMessage", "DontStarveSeed" };
		if (r.Count > 1 && r.Any(m => !order.Contains(m.ContainingType.Name))) throw new Unsupported(at, "the order of an event's subscribers");
		return r.OrderBy(m => order.IndexOf(m.ContainingType.Name)).ToList();
	}
	/// The names of a source class and of those derived from it.
	public List<string> SourceClasses(INamedTypeSymbol t) => Derived(_c.Assembly.GlobalNamespace, t).Append(t).Where(x => !x.IsAbstract).Select(x => x.Name).Distinct().OrderBy(x => x, StringComparer.Ordinal).ToList();
	/// `skip NAME`: a method that changes nothing in the state.
	public bool Skipped(IMethodSymbol m) => m.ReturnsVoid && Facts.Skip.Contains(m.ContainingType.ToDisplayString() + "." + m.Name);
	public static bool Later(IMethodSymbol m) { string n = PlayName(m), c = m.ContainingType.ToDisplayString(); return Facts.Later.Any(l => l.EndsWith("*") ? n.StartsWith(l.TrimEnd('*')) : l == n || m.MethodKind != MethodKind.Constructor && (l == c || c.StartsWith(l + "."))); }

	/// Whether a struct's method can change the struct.
	public bool Mutates(IMethodSymbol m)
	{
		foreach (var r in m.DeclaringSyntaxReferences)
		{
			var body = r.GetSyntax();
			var sm = _c.GetSemanticModel(body.SyntaxTree);
			foreach (var n in body.DescendantNodes())
			{
				if (n is ThisExpressionSyntax && n.Parent is not MemberAccessExpressionSyntax) return true;
				ExpressionSyntax target = n is AssignmentExpressionSyntax x ? x.Left : n is PrefixUnaryExpressionSyntax pre && (pre.IsKind(SyntaxKind.PreIncrementExpression) || pre.IsKind(SyntaxKind.PreDecrementExpression)) ? pre.Operand
					: n is PostfixUnaryExpressionSyntax post ? post.Operand : n is ArgumentSyntax arg && !arg.RefKindKeyword.IsKind(SyntaxKind.None) ? arg.Expression : null;
				if (target != null && !(sm.GetSymbolInfo(target).Symbol is ILocalSymbol or IParameterSymbol or null)) return true;
				if (n is InvocationExpressionSyntax inv && sm.GetSymbolInfo(inv).Symbol is IMethodSymbol o && !o.IsStatic && o.ContainingType.IsValueType) return true;
			}
		}
		return false;
	}

	// ---- the run ----

	public void Run(List<string> passes)
	{
		var wg = _c.GetTypeByMetadataName("Terraria.WorldGen");
		var add = (MethodDeclarationSyntax)wg.GetMembers("AddPasses").Single().DeclaringSyntaxReferences[0].GetSyntax();
		var sm = _c.GetSemanticModel(add.SyntaxTree);
		var weights = new Dictionary<string, string>();
		var map = (VariableDeclaratorSyntax)_c.GetTypeByMetadataName("Terraria.GameContent.Generation.PassLegacy").GetMembers("_weightMap").Single().DeclaringSyntaxReferences[0].GetSyntax();
		foreach (var e in map.DescendantNodes().OfType<InitializerExpressionSyntax>().Where(e => e.IsKind(SyntaxKind.ComplexElementInitializerExpression)))
			weights[(string)((LiteralExpressionSyntax)e.Expressions[0]).Token.Value] = F64((double)(float)((LiteralExpressionSyntax)e.Expressions[1]).Token.Value);
		var bodies = new Dictionary<string, AnonymousFunctionExpressionSyntax>(); var classes = new Dictionary<string, INamedTypeSymbol>();
		foreach (var inv in add.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i => i.Expression.ToString() == "AddGenerationPass"))
		{
			var args = inv.ArgumentList.Arguments;
			string name = args[0].Expression is BaseObjectCreationExpressionSyntax ? null : Text(sm, args[0].Expression);
			string weight = null;
			if (name == null)
			{
				var t = (INamedTypeSymbol)sm.GetTypeInfo(args[0].Expression).Type;
				var init = t.DeclaringSyntaxReferences[0].GetSyntax().DescendantNodes().OfType<ConstructorInitializerSyntax>().FirstOrDefault();
				if (init == null) { _order.Add(("?" + t.Name, "0.0", "")); continue; }
				var tm = _c.GetSemanticModel(init.SyntaxTree);
				// `new DitherSnakePass(NAME)`: the class hands its own parameter on.
				name = Text(tm, init.ArgumentList.Arguments[0].Expression) ?? (tm.GetSymbolInfo(init.ArgumentList.Arguments[0].Expression).Symbol is IParameterSymbol np && args[0].Expression is ObjectCreationExpressionSyntax { ArgumentList: { } nl } && nl.Arguments.Count > np.Ordinal ? Text(sm, nl.Arguments[np.Ordinal].Expression) : null) ?? "?" + t.Name;
				classes[name] = t;
				if (init.ArgumentList.Arguments.Count > 1) weight = F64(Convert.ToDouble(tm.GetConstantValue(init.ArgumentList.Arguments[1].Expression).Value ?? 0.0));
			}
			else if (args.Count == 3) weight = F64(Convert.ToDouble(sm.GetConstantValue(args[1].Expression).Value));
			if (args.Last().Expression is AnonymousFunctionExpressionSyntax f) bodies[name] = f;
			string cond = string.Join(" && ", inv.Ancestors().TakeWhile(x => x != add).OfType<IfStatementSyntax>().Reverse().Select(i => (i.Else != null && i.Else.Span.Contains(inv.Span) ? "!(" : "(") + i.Condition + ")"));
			_order.Add((name, weight ?? (weights.TryGetValue(name, out string w) ? w : "1.0"), cond));
		}
		foreach (string p in passes)
		{
			if (p.StartsWith("method ") || p.StartsWith("delegate ") || p.StartsWith("function "))
			{
				string full = p.Substring(p.IndexOf(' ')).Trim(), cls = full.Substring(0, full.LastIndexOf('.')), pat = "^" + System.Text.RegularExpressions.Regex.Escape(full.Substring(cls.Length + 1)).Replace("\\*", ".*") + "$";
				var ms = _c.GetTypeByMetadataName(cls)?.GetMembers().OfType<IMethodSymbol>().Where(m => m.MethodKind == MethodKind.Ordinary && System.Text.RegularExpressions.Regex.IsMatch(m.Name, pat)).ToList();
				if (ms == null || ms.Count == 0) Errors.Add("no method " + full);
				else if (p[0] == 'd') foreach (var m in ms) Try(() => _delegates.Add((m.ContainingType.Name + "." + m.Name, Method(m, null), "dyn for<'x> Fn(" + string.Join(", ", m.Parameters.Select(q => Type(q.Type, null)).Prepend("&'x Gen")) + ")" + (m.ReturnsVoid ? "" : " -> " + Type(m.ReturnType, null)))));
				else foreach (var m in ms) Try(() => { Method(m, null); if (p[0] == 'm') _roots.Add(m); });
				continue;
			}
			bodies.TryGetValue(p, out var f);
			if (f == null && !classes.ContainsKey(p)) { Errors.Add("no pass named " + p + " with a body in AddPasses"); continue; }
			string fn = "pass_" + Snake(p.Replace("&", "and").Replace(" ", "").Replace(",", "").Replace("-", "").Replace("'", ""));
			_passFns[p] = "passes::" + fn;
			Module(wg);
			if (!_modules.ContainsKey("passes")) _modules["passes"] = new SortedDictionary<string, string>(StringComparer.Ordinal);
			Try(() =>
			{
				if (f == null)
				{
					var t = classes[p];
					var apply = t.GetMembers("ApplyPass").OfType<IMethodSymbol>().Single();
					_passNames[t.ToDisplayString()] = p;
					_modules["passes"][fn] = "/// The pass \"" + p + "\" (" + Program.Place(apply.DeclaringSyntaxReferences[0].GetSyntax()).Split(' ')[0] + ").\npub fn " + fn + "<'a>(g: &'a Gen) {\nlet pass = " + Fresh(t, null) + ";\n" + Method(apply, null) + "(g, &pass);\n}\n";
					return;
				}
				var body = ((IAnonymousFunctionOperation)sm.GetOperation(f)).Body;
				_modules["passes"][fn] = "/// The pass \"" + p + "\" (" + Program.Place(f).Split(' ')[0] + ").\npub fn " + fn + "<'a>(g: &'a Gen) " + new Emit(this, null) { Pass = p }.Body(body) + "\n";
			});
		}
		// A class made late can bring an override for a virtual method called early, and the other way round.
		do
		{
			while (_queue.Count > 0)
			{
				var s = (IMethodSymbol)_queue.Dequeue();
				Try(() => { string fn = Function(s); if (!_modules[Module(s.ContainingType)].TryAdd(MethodName(s), fn)) throw new Unsupported(null, "two methods have the name " + Module(s.ContainingType) + "::" + MethodName(s)); MethodCount++; });
			}
			foreach (var v in _virtuals.ToList()) foreach (var i in Implementations(v)) Try(() => Method(i.m, null));
		} while (_queue.Count > 0);
		Try(Dispatchers);
	}
	readonly Dictionary<string, string> _passNames = new Dictionary<string, string>();

	// ---- the configuration ----

	System.Text.Json.JsonElement? _config;
	/// An entry of the generator's configuration file, as `Passes.NAME.ENTRY` or `Biomes.NAME`.
	System.Text.Json.JsonElement? Config(params string[] path)
	{
		if (_config == null)
		{
			string wg = _c.GetTypeByMetadataName("Terraria.WorldGen").DeclaringSyntaxReferences[0].SyntaxTree.FilePath;
			string file = Path.Combine(Path.GetDirectoryName(Path.GetDirectoryName(wg)), "Terraria.GameContent.WorldBuilding.Configuration.json");
			_config = System.Text.Json.JsonDocument.Parse(File.ReadAllText(file), new System.Text.Json.JsonDocumentOptions { CommentHandling = System.Text.Json.JsonCommentHandling.Skip }).RootElement;
		}
		var e = _config.Value;
		foreach (string p in path) if (!e.TryGetProperty(p, out e)) return null;
		return e;
	}
	/// `configuration.Get<T>("ENTRY")`.
	public string PassSetting(string pass, IMethodSymbol m, string entry, SyntaxNode at)
	{
		if (pass == null && !_passNames.TryGetValue(m == null ? "" : _within, out pass)) throw new Unsupported(at, "a setting of an unknown pass");
		return Json(Config("Passes", pass, entry) ?? throw new Unsupported(at, "the setting " + entry + " of " + pass + " is not in the configuration"), m.TypeArguments[0], at);
	}
	string _within = "";
	/// How many names each category of townsfolk names has. As in vanilla's `LanguageManager` only the English files make categories; a key with `$` is a variation.
	string Names()
	{
		string folder = Path.GetDirectoryName(Path.GetDirectoryName(_c.GetTypeByMetadataName("Terraria.WorldGen").DeclaringSyntaxReferences[0].SyntaxTree.FilePath));
		var n = new SortedDictionary<string, HashSet<string>>(StringComparer.Ordinal);
		foreach (string f in Directory.GetFiles(folder, "Terraria.Localization.Content.en-US*.json").OrderBy(x => x, StringComparer.Ordinal))
			foreach (var c in System.Text.Json.JsonDocument.Parse(File.ReadAllText(f), new System.Text.Json.JsonDocumentOptions { CommentHandling = System.Text.Json.JsonCommentHandling.Skip, AllowTrailingCommas = true }).RootElement.EnumerateObject())
				if (c.Name.Contains("Names") || c.Name == "Epitaph") foreach (var k in c.Value.EnumerateObject()) if (!k.Name.Contains('$')) { if (!n.TryGetValue(c.Name, out var s)) n[c.Name] = s = new HashSet<string>(); s.Add(k.Name); }
		return string.Concat(n.Select(c => c.Key + "\t" + c.Value.Count + "\n"));
	}
	/// `configuration.CreateBiome<T>()`: a new object with the settings of the file.
	public string Biome(INamedTypeSymbol t, SyntaxNode at) => Config("Biomes", t.Name) is System.Text.Json.JsonElement e ? Json(e, t, at) : Fresh(t, at);
	/// A JSON file inside the program.
	public string Resource(string name, ITypeSymbol t, SyntaxNode at)
	{
		string folder = Path.GetDirectoryName(Path.GetDirectoryName(_c.GetTypeByMetadataName("Terraria.WorldGen").DeclaringSyntaxReferences[0].SyntaxTree.FilePath));
		return Json(System.Text.Json.JsonDocument.Parse(File.ReadAllText(Path.Combine(folder, name)), new System.Text.Json.JsonDocumentOptions { CommentHandling = System.Text.Json.JsonCommentHandling.Skip, AllowTrailingCommas = true }).RootElement, t, at);
	}
	/// `IdDictionary.Create(typeof(X), typeof(id))`: the constants of the id's type below `Count`, by name.
	public string Names(INamedTypeSymbol ids, SyntaxNode at) => string.Concat(IdNames(ids, at).Select(f => "\"" + f.name + "\" => " + f.id + "i32,\n"));
	public INamedTypeSymbol NpcIds => _c.GetTypeByMetadataName("Terraria.ID.NPCID");
	public INamedTypeSymbol BuffIds => _c.GetTypeByMetadataName("Terraria.ID.BuffID");
	public INamedTypeSymbol ProjectileIds => _c.GetTypeByMetadataName("Terraria.ID.ProjectileID");
	public INamedTypeSymbol TileIds => _c.GetTypeByMetadataName("Terraria.ID.TileID");
	public INamedTypeSymbol WallIds => _c.GetTypeByMetadataName("Terraria.ID.WallID");
	public INamedTypeSymbol ItemIds => _c.GetTypeByMetadataName("Terraria.ID.ItemID");
	/// `X.Search.GetName(id)`: a function beside the class.
	public string NameOf(INamedTypeSymbol ids, SyntaxNode at)
	{
		string mod = Module(ids);
		if (!_modules.ContainsKey(mod)) _modules[mod] = new SortedDictionary<string, string>(StringComparer.Ordinal);
		_modules[mod]["search_name"] = "/// `" + CsName(ids) + ".Search.GetName(id)`.\npub fn search_name(id: i32) -> Str {\nStr::new(match id {\n" + string.Concat(IdNames(ids, at).GroupBy(f => f.id).Select(f => f.Key + " => \"" + f.First().name + "\",\n")) + "_ => throw(\"KeyNotFoundException\"),\n})\n}\n";
		_modules[mod]["search_id"] = "/// `" + CsName(ids) + ".Search.TryGetId(name, ..)`.\npub fn search_id(name: &str) -> Option<i32> {\nSome(match name {\n" + Names(ids, at) + "_ => return None,\n})\n}\n";
		return mod + "::search_name";
	}
	List<(string name, long id)> IdNames(INamedTypeSymbol ids, SyntaxNode at)
	{
		if (ids.GetMembers("Count").SingleOrDefault() is not IFieldSymbol count) throw new Unsupported(at, "the names of " + Full(ids));
		var fields = ids.GetMembers().OfType<IFieldSymbol>().Where(f => f.IsConst && f.DeclaredAccessibility == Accessibility.Public && f.Name != "Count").ToList();
		var top = StartValue(count)?.ConstantValue ?? default;
		long max = count.HasConstantValue ? Convert.ToInt64(count.ConstantValue) : top.HasValue ? Convert.ToInt64(top.Value) : throw new Unsupported(at, "the number of names of " + Full(ids));
		return fields.Where(f => SymbolEqualityComparer.Default.Equals(f.Type, count.Type) && Convert.ToInt64(f.ConstantValue) < max).Select(f => (f.Name, Convert.ToInt64(f.ConstantValue))).ToList();
	}
	string Json(System.Text.Json.JsonElement e, ITypeSymbol t, SyntaxNode at)
	{
		if (Prim(t) == "f32") return F64((double)(float)e.GetDouble()) + "f32";
		if (t.SpecialType == SpecialType.System_String) return "Str::new(" + SymbolDisplay.FormatLiteral(e.GetString(), true) + ")";
		if (t is INamedTypeSymbol d && Full(d.OriginalDefinition) == "System.Collections.Generic.Dictionary<TKey, TValue>")
			return "{\nlet d_ = " + Type(t, at).Replace("Map<", "Map::<") + "::new();\n" + string.Concat(e.EnumerateObject().Select(p => "d_.add(Str::new(" + SymbolDisplay.FormatLiteral(p.Name, true) + "), " + Json(p.Value, d.TypeArguments[1], at) + ");\n")) + "d_\n}";
		if (t.TypeKind == TypeKind.Enum) return Convert.ToString(((IFieldSymbol)t.GetMembers(e.GetString()).Single()).ConstantValue, CultureInfo.InvariantCulture) + Prim(t);
		if (Prim(t) == "f64") return F64(e.GetDouble()) + "f64";
		if (Prim(t) == "i32") return e.GetInt32() + "i32";
		if (Prim(t) != null || !(t is INamedTypeSymbol c) || c.TypeKind != TypeKind.Class || !IsSource(c)) throw new Unsupported(at, "a setting of the type " + Full(t));
		return "{\nlet o_ = " + Fresh(c, at) + ";\n" + Fill(e, c, at) + "o_\n}";
	}
	/// Writes the settings into the object `o_`. As the JSON library does it, an object that a field already holds is filled, not replaced: vanilla
	/// overwrites the shared `WorldGenRange.Empty` this way.
	string Fill(System.Text.Json.JsonElement e, INamedTypeSymbol c, SyntaxNode at)
	{
		string b = "";
		foreach (var p in e.EnumerateObject())
		{
			var f = c.GetMembers().Where(x => x is IFieldSymbol || x is IPropertySymbol xp && IsAuto(xp)).SingleOrDefault(x => x.GetAttributes().Any(y => y.AttributeClass.Name == "JsonPropertyAttribute" && ((y.ConstructorArguments.FirstOrDefault().Value as string) ?? x.Name) == p.Name));
			if (f == null) throw new Unsupported(at, "the setting " + p.Name + " of " + Full(c));
			var ft = (f as IFieldSymbol)?.Type ?? ((IPropertySymbol)f).Type;
			string n = "o_." + InstanceField(f, ft, at);
			if (p.Value.ValueKind != System.Text.Json.JsonValueKind.Object) b += n + ".set(" + Json(p.Value, ft, at) + ");\n";
			else b += "if " + n + ".get().is_null() {\n" + n + ".set(" + Fresh((INamedTypeSymbol)ft, at) + ");\n}\n{\nlet o_ = " + n + ".get();\n" + Fill(p.Value, (INamedTypeSymbol)ft, at) + "}\n";
		}
		return b;
	}

	/// A string constant, or a static field that is set to one where it is declared.
	static string Text(SemanticModel sm, ExpressionSyntax e)
	{
		if (sm.GetConstantValue(e).Value is string s) return s;
		if (sm.GetSymbolInfo(e).Symbol is IFieldSymbol f && f.DeclaringSyntaxReferences.Length == 1 && f.DeclaringSyntaxReferences[0].GetSyntax() is VariableDeclaratorSyntax v && v.Initializer?.Value is LiteralExpressionSyntax l) return l.Token.Value as string;
		return null;
	}

	void Try(Action a) { try { a(); } catch (Unsupported e) { if (!Errors.Contains(e.Message)) Errors.Add(e.Message); } }

	/// The parameters and the result of a method in Rust; the type of `this`.
	void Header(IMethodSymbol m, SyntaxNode d, out List<string> ps, out string ret)
	{
		ps = new List<string> { "g: &'a Gen" };
		if (!m.IsStatic && m.MethodKind != MethodKind.Constructor)
		{
			string t = Type(OfEntity(m) ? Self : m.ContainingType, d);
			ps.Add("this: " + (IsTile(m.ContainingType) ? t : m.ContainingType.IsValueType ? "&mut " + t : "&" + t));
		}
		ps.AddRange(m.Parameters.Where(p => !Dropped(p.Type)).Select(p => p.RefKind == RefKind.None ? "mut " + VarName(p) + ": " + Type(p.Type, d) : VarName(p) + (Aliased(m) ? ": &Var<" + Type(p.Type, d) + ">" : ": &mut " + Type(p.Type, d))));
		ret = m.MethodKind == MethodKind.Constructor ? " -> " + Type(m.ContainingType, d) : m.ReturnsVoid ? "" : " -> " + Type(m.ReturnType, d);
	}

	public static bool IsStage(IMethodSymbol m) => m.ContainingType.ToDisplayString() == "Terraria.Main" && m.Name is "Initialize" or "Initialize_AlmostEverything";
	string Function(IMethodSymbol m)
	{
		// How an item lies in the hand, what a blade reaches and what mining counts for: the game itself says whether somebody plays here (trs_game/src/host.rs).
		// So does the sound of a tile that is struck or breaks (`WorldGen.KillTile`).
		if (Facts.Play && (m.ContainingType.ToDisplayString(), m.Name) is ("Terraria.Player", "ItemCheck_ApplyHoldStyleOfVanilla" or "ItemCheck_ApplyUseStyleOfVanilla" or "ItemCheck_GetMeleeHitbox" or "PickTileOfVanilla") or ("Terraria.WorldGen", "KillTile") && Facts.Fixed.Remove("Terraria.Main.dedServ", out object server))
			try { return FunctionText(m); } finally { Facts.Fixed["Terraria.Main.dedServ"] = server; }
		// The program is not a server yet while it starts: constructors, which run then and later, look at the network mode itself.
		if (!Facts.Play || (m.MethodKind is not (MethodKind.Constructor or MethodKind.StaticConstructor) && !IsStage(m) && !(m.Name is "NewDust" or "NewGore")) || !Facts.Fixed.Remove("Terraria.Main.netMode", out object mode)) return FunctionText(m);
		try { return FunctionText(m); } finally { Facts.Fixed["Terraria.Main.netMode"] = mode; }
	}
	string FunctionText(IMethodSymbol m)
	{
		if (m.DeclaringSyntaxReferences.Length != 1) throw new Unsupported(null, m.ToDisplayString() + " has " + m.DeclaringSyntaxReferences.Length + " bodies");
		var d = m.DeclaringSyntaxReferences[0].GetSyntax();
		var sm = _c.GetSemanticModel(d.SyntaxTree);
		_within = m.ContainingType.ToDisplayString();
		bool ctor = m.MethodKind == MethodKind.Constructor;
		bool obj = ctor && !m.ContainingType.IsValueType;
		bool init = obj && HasInit(m.ContainingType);
		Header(m, d, out var ps, out string ret);
		string b, first = "";
		if (ctor && d is TypeDeclarationSyntax)
		{
			// `struct Block(double x, double y)`: the constructor is the field initializers.
			if (obj && !init) throw new Unsupported(d, "a class with a primary constructor");
			if (obj)
			{
				// `class X(S settings) : Base(settings)`: `Fresh` has the field initializers, the base constructor is what is left.
				var bc = ((TypeDeclarationSyntax)d).BaseList?.Types.OfType<PrimaryConstructorBaseTypeSyntax>().SingleOrDefault();
				first = bc == null ? BaseInit(m.ContainingType, "this", d) : new Emit(this, m, "()", true).BaseCall(sm.GetOperation(bc) as IInvocationOperation ?? throw new Unsupported(d, "the base call of a primary constructor"));
				b = "{\n}";
			}
			else b = "{\n" + Initializers(m.ContainingType, d, (n, v) => "this." + n + " = " + (Facts.Play && n == "tile" && m.Parameters.Any(p => p.Name == v && IsTile(p.Type)) ? "HeldTile::new(" + v + ")" : v) + ";\n") + "}";
		}
		else
		{
			var op = sm.GetOperation(d);
			IBlockOperation body = op is IMethodBodyOperation mb ? mb.BlockBody ?? mb.ExpressionBody : op is IConstructorBodyOperation cb ? cb.BlockBody ?? cb.ExpressionBody : op as IBlockOperation;
			if (body == null) throw new Unsupported(d, "a method without a body");
			var call = op is IConstructorBodyOperation co && co.Initializer is IExpressionStatementOperation io ? io.Operation as IInvocationOperation : null;
			if (call != null && (call.TargetMethod.ContainingType.SpecialType == SpecialType.System_Object || !IsSource(call.TargetMethod.ContainingType))) call = null;
			var e = new Emit(this, m, m.ReturnsVoid ? "()" : Type(m.ReturnType, d), init);
			if (Facts.Play && call != null && !obj) first = "this = " + e.Value(call.TargetMethod, call) + ";\n";
			else if (call != null && IsEntity(call.TargetMethod.ContainingType) && call.TargetMethod.IsImplicitlyDeclared) call = null;
			else if (call != null && !init) throw new Unsupported(d, "a constructor that calls another");
			if (init) first = call != null && call.TargetMethod.IsImplicitlyDeclared ? BaseInit(m.ContainingType, "this", d) : call != null ? e.BaseCall(call) : BaseInit(m.ContainingType, "this", d);
			b = e.Body(body);
			if (Facts.Play && Facts.Marks.TryGetValue(m.ContainingType.ToDisplayString() + "." + m.Name, out string mark)) b = "{\nlet _mark = crate::tell::" + mark + "(g" + (m.IsStatic ? "" : ", this") + ");\n" + b + "\n}";
		}
		string text = "/// `" + CsName(m.ContainingType).Replace("Terraria.", "") + "." + m.Name + "` (" + Program.Place(d).Split(' ')[0] + ").\n", name = MethodName(m);
		if (init)
		{
			string ty = Type(m.ContainingType, d);
			string r = text + "pub fn init" + name.Substring(3) + "<'a>(" + string.Join(", ", ps.Take(1).Append("this: &" + ty).Concat(ps.Skip(1))) + ") {\n" + first + b.Substring(2) + "\n";
			if (m.ContainingType.IsAbstract) return r;
			return r + "\n" + text + "#[inline]\npub fn " + name + "<'a>(" + string.Join(", ", ps) + ")" + ret + " {\nlet o_ = " + Fresh(m.ContainingType, d) + ";\ninit" + name.Substring(3) + "(g, &o_" + string.Concat(m.Parameters.Where(p => !Dropped(p.Type)).Select(p => ", " + VarName(p))) + ");\no_\n}\n";
		}
		if (obj) b = "{\nlet this_ = " + Fresh(m.ContainingType, d) + ";\nlet this = &this_;\n" + b.Substring(1, b.Length - 2) + "\nthis_.clone()\n}";
		else if (ctor) b = "{\nlet mut this = Struct::default();\n" + (Facts.Play ? first : "") + b.Substring(1, b.Length - 2) + "\nthis\n}";
		int lines = b.Count(ch => ch == '\n');
		return text + (lines < 25 ? "#[inline]\n" : "") + "pub fn " + name + "<'a>(" + string.Join(", ", ps) + ")" + ret + " " + b + "\n";
	}

	/// The field initializers of one class or struct in their order.
	string Initializers(INamedTypeSymbol t, SyntaxNode at, Func<string, string, string> set)
	{
		string sets = "";
		foreach (var m in t.GetMembers())
			foreach (var r in m.IsStatic || m.IsImplicitlyDeclared ? Enumerable.Empty<SyntaxReference>() : m.DeclaringSyntaxReferences)
			{
				var init = r.GetSyntax() is VariableDeclaratorSyntax v ? v.Initializer : r.GetSyntax() is PropertyDeclarationSyntax p ? p.Initializer : null;
				if (init == null) continue;
				var mt = (m as IFieldSymbol)?.Type ?? ((IPropertySymbol)m).Type;
				// A plain `object` is there to be locked.
				if (Facts.IsCut(mt) || mt.SpecialType == SpecialType.System_Object) continue;
				var op = (ISymbolInitializerOperation)_c.GetSemanticModel(init.SyntaxTree).GetOperation(init);
				// Nothing translated reads a field the state leaves out, so a value made only of new objects need not be made.
				if (Facts.Play && Left.ContainsKey(CsName(m.ContainingType) + "." + m.Name) && !op.Descendants().Any(o => o is IInvocationOperation i && i.TargetMethod.ContainingType.DeclaringSyntaxReferences.Length > 0)) continue;
				sets += set(InstanceField(m, mt, at), new Emit(this, null).Value(op.Value));
			}
		return sets;
	}

	/// A new object with its field initializers done.
	/// `Activator.CreateInstance(GetType())`.
	public string SameKind(INamedTypeSymbol family, string of, SyntaxNode at)
	{
		var kinds = _c.GetSymbolsWithName(n => true, SymbolFilter.Type).OfType<INamedTypeSymbol>().Where(k => !k.IsAbstract && k.TypeKind == TypeKind.Class && k.TypeArguments.Length == 0).Where(k => { for (var b = k; b != null; b = b.BaseType) if (SymbolEqualityComparer.Default.Equals(b, family)) return true; return false; }).OrderBy(k => Kind(k), StringComparer.Ordinal);
		return "match " + of + ".kind.get() {\n" + string.Concat(kinds.Select(k => Made(k) + " => " + ByDefault(k, at) + ",\n")) + "_ => throw(\"no such kind\"),\n}";
	}
	/// `new T()`, with the constructor's own work.
	string ByDefault(INamedTypeSymbol t, SyntaxNode at)
	{
		var c = t.InstanceConstructors.FirstOrDefault(c => c.Parameters.Length == 0);
		if (c != null && !c.IsImplicitlyDeclared) return Method(c, at) + "(g)";
		string bi = BaseInit(t, "&n_", at);
		return bi == "" ? Fresh(t, at) : "{\nlet n_ = " + Fresh(t, at) + ";\n" + bi + "n_\n}";
	}
	public string Fresh(INamedTypeSymbol t, SyntaxNode at)
	{
		string ty = Type(t, at), sets = "";
		for (var c = t; c != null; c = Base(c) ?? (Facts.Play && IsEntity(c.BaseType) ? c.BaseType : null)) sets += Initializers(c, at, (n, v) => "o_." + n + ".set(" + v + ");\n");
		if (ListBase(t) != null) sets += "o_.base_.set(List::new());\n";
		if (InFamily(t)) sets = "o_.kind.set(" + Made(t) + ");\n" + sets;
		string make = ty.Substring(0, 3) + "::new(" + ty.Substring(4, ty.Length - 5) + "::default())";
		return sets == "" ? make : "{\nlet o_ = " + make + ";\n" + sets + "o_\n}";
	}

	public static string F64(double d)
	{
		if (double.IsNaN(d)) return "f64::NAN";
		if (double.IsInfinity(d)) return d > 0 ? "f64::INFINITY" : "f64::NEG_INFINITY";
		string s = d.ToString("R", CultureInfo.InvariantCulture);
		return s.Contains('.') || s.Contains('E') ? s.Replace("E+", "e").Replace("E", "e") : s + ".0";
	}

	// ---- the files ----

	/// The table of methods for the probes: those whose parameters can be made from a number or from the place in the world.
	(string, string) Calls()
	{
		string table = "", calls = ""; int n = 0;
		foreach (var m in _roots)
		{
			var args = new List<string>(); string lets = "", outs = ""; bool ok = true;
			for (int k = 0; k < m.Parameters.Length; k++)
			{
				var p = m.Parameters[k]; string prim = Prim(p.Type);
				if (p.RefKind != RefKind.None && prim != null) { lets += $"let mut o{k}: {prim} = Default::default();\n"; args.Add($"&mut o{k}"); outs += $", o{k} as i32"; }
				else if (prim == "bool") args.Add($"a[{k}] != 0");
				else if (prim != null && prim[0] != 'f') args.Add($"a[{k}] as {prim}");
				else if (IsTile(p.Type)) args.Add("g.grid.at(x, y)");
				else if (p.Type.Name == "Point") args.Add("Point::new(x, y)");
				else if (p.Type.Name == "TileColorCache") args.Add("Default::default()");
				else ok = false;
			}
			if (!ok) continue;
			table += m.Name + string.Concat(m.Parameters.Select(p => "\t" + p.Name + ":" + p.Type.MetadataName + (p.RefKind == RefKind.None ? "" : "&"))) + "\n";
			string call = Method(m, null) + "(" + string.Join(", ", args.Prepend("g")) + ")";
			string ret = m.ReturnsVoid ? "" : m.ReturnType.Name == "Point" ? "v.x.wrapping_mul(31).wrapping_add(v.y)" : "v as i32";
			calls += $"{n++} => {{\n{lets}{(ret == "" ? "" : "let v = ")}{call};\nvec![{(ret == "" ? "0" : ret)}{outs}]\n}}\n";
		}
		return (table, calls);
	}

	/// The structs, classes and static fields of one module.
	void Definitions(string key, StringBuilder b)
	{
		if (_structs.TryGetValue(key, out string st)) b.Append(st).Append('\n');
		if (_classFields.TryGetValue(key, out var cf))
		{
			bool family = InFamily(_moduleOwner[key]);
			var made = _made.TryGetValue(key, out var ml) ? ml.OrderBy(t => CsName(t), StringComparer.Ordinal).ToList() : new List<INamedTypeSymbol>();
			for (int i = 0; i < made.Count; i++) b.Append($"/// `{CsName(made[i])}`.\npub const {Kind(made[i])}: u16 = {i + 1};\n");
			string only(string f)
			{
				if (!_fieldOwner.TryGetValue(key + "." + f, out var o) || SymbolEqualityComparer.Default.Equals(o, _moduleOwner[key])) return "";
				var ks = made.Where(t => Is(t, o)).Select(Kind).ToList();
				return ks.Count == 0 ? "if false " : "if matches!(self.kind.get(), " + string.Join(" | ", ks) + ") ";
			}
			string visit(KeyValuePair<string, (string cs, string ty)> f) { string call = $"f(\"{f.Value.cs}\", &self.{f.Key})", when = only(f.Key); return when == "" ? call + ";\n" : when + "{\n" + call + ";\n}\n"; }
			b.Append("/// `" + CsName(_moduleOwner[key]) + "`" + (family ? " and the classes derived from it" : "") + ": the fields the translated code uses.\n#[derive(Default)]\npub struct Object {\n" + (family ? "/// The class the object was made as.\npub kind: Var<u16>,\n" : "") + string.Concat(cf.Select(f => $"pub {f.Key}: Var<{f.Value.ty}>,\n")) + "}\n");
			// `MemberwiseClone`.
			if (key == "item") b.Append("impl Object {\npub fn copy(&self) -> Ref<Object> {\nRef::new(Object { " + string.Concat(cf.Select(f => f.Key + ": Var::new(self." + f.Key + ".get()), ")) + "})\n}\n}\n");
			b.Append("impl crate::check::Fields for Object {\nfn visit(&self, f: &mut dyn FnMut(&str, &dyn crate::check::Field)) {\n" + string.Concat(cf.Where(f => f.Key != "base_").Select(visit)) + (cf.ContainsKey("base_") ? "crate::check::list_base(&self.base_, f);\n" : "") + "}\n"
				+ (made.Count == 0 ? "" : "fn set_class(&self, name: &str) {\nself.kind.set(match name {\n" + string.Concat(made.Select(t => $"\"{CsName(t)}\" => {Kind(t)},\n")) + "_ => 0,\n});\n}\n") + "}\n\n");
			if (key == "item")
				b.Append("impl Object {\npub fn record(&self) -> terraria_rs::item_record::ItemRecord {\nlet mut r = terraria_rs::item_record::ItemRecord::default();\n" + string.Concat(cf.Where(f => _itemRecord.Contains(f.Key)).Select(f => $"r.{f.Key} = self.{f.Key}.get(){(f.Value.ty == "bool" ? " as u8" : "")};\n")) + "r\n}\n"
					+ "pub fn set_record(&self, r: &terraria_rs::item_record::ItemRecord) {\n" + string.Concat(cf.Where(f => _itemRecord.Contains(f.Key)).Select(f => $"self.{f.Key}.set(r.{f.Key}{(f.Value.ty == "bool" ? " != 0" : "")});\n")) + "}\n}\n\n");
		}
		if (_statics.TryGetValue(key, out var sf))
		{
			b.Append("/// The static fields of `" + CsName(_moduleOwner[key]) + "` the translated code uses.\n#[derive(Default)]\npub struct Statics {\n" + string.Concat(sf.Select(f => $"pub {f.Key}: Var<{f.Value.ty}>,\n")) + "}\n");
			b.Append("impl Statics {\npub fn visit(&self, f: &mut dyn FnMut(&str, &dyn crate::check::Field)) {\n" + string.Concat(sf.Where(f => !_inits.ContainsKey("g." + key + "." + f.Key)).Select(f => $"f(\"{f.Value.cs}\", &self.{f.Key});\n")) + "}\n}\n\n");
		}
	}

	/// The files of the running game's state (GameState).
	public Dictionary<string, string> StateFiles()
	{
		const string head = "// @generated by tools/worldgen-translate from the decompiled C#. Do not edit: change the translator or state.txt and run tools/worldgen-translate/run-state.sh.\n";
		var r = new Dictionary<string, string>();
		var used = _modules.Keys.Where(m => _statics.ContainsKey(m) || _classFields.ContainsKey(m) || _structs.ContainsKey(m) || _modules[m].Count > 0).ToList();
		foreach (string m in used) { var b = new StringBuilder(head + "use super::*;\n\n"); Definitions(m, b); foreach (var f in _modules[m]) b.Append(f.Value).Append('\n'); r[m + ".rs"] = b.Replace("crate::check", "trs_worldgen::check").Replace("crate::struct_val!", "trs_worldgen::struct_val!").ToString(); }
		var s = _statics.Keys.ToList();
		r["statics.rs"] = head + "use super::*;\n\n/// Every static field of the running game, by class.\n#[derive(Default)]\npub struct Statics {\n" + string.Concat(s.Select(m => $"pub {m}: {m}::Statics,\n")) + "}\nimpl Statics {\n/// Every static field with its C# name.\npub fn visit(&self, f: &mut dyn FnMut(&str, &dyn trs_worldgen::check::Field)) {\n" + string.Concat(s.Select(m => $"self.{m}.visit(f);\n")) + "}\n}\n";
		r["mod.rs"] = head + "// The C# text decides the shape of this code, not Rust's habits.\n#![allow(unused_mut, unused_variables, unused_assignments, unused_parens, unused_imports, unused_braces, unused_labels, unused_unsafe, unreachable_code, dead_code, private_interfaces, arithmetic_overflow)]\n#![allow(clippy::all)]\n\npub use crate::game::Game as Gen;\npub use std::rc::Rc;\npub use crate::effects::SlotId;\npub use crate::entity::{Any, Body, Entity};\npub use trs_worldgen::rt::*;\npub use trs_worldgen::tile::{Grid, HeldTile, LooseTiles, Tile, TileData, TileRef};\npub use trs_worldgen::io::{BitSet2D, Guid, Stack, Stream};\npub use trs_worldgen::vals::*;\n\n" + string.Concat(used.Append("statics").Append("starts").Append("delegates").OrderBy(x => x, StringComparer.Ordinal).Select(m => $"pub mod {m};\n"));
		r["delegates.rs"] = head + "use super::*;\n\n/// A method that stands in a hook of the tile object table, by its C# name: a `Fun` of the hook's type.\npub fn find(name: &str) -> Option<Box<dyn std::any::Any>> {\nSome(match name {\n" + string.Concat(HookMethods.Select(h => $"\"{h.Key}\" => Box::new(Fun::<{h.Value.type.Substring(4, h.Value.type.Length - 5).Replace("'a", "'x")}>::Method(\"{h.Value.path}\", Rc::new({h.Value.path}))),\n")) + "_ => return None,\n})\n}\n";
		// Which kinds of NPC the bestiary has a text for (`Language.Exists`).
		r["bestiary_texts.txt"] = string.Concat(System.Text.Json.JsonDocument.Parse(File.ReadAllText(Path.Combine(Path.GetDirectoryName(Path.GetDirectoryName(_c.GetTypeByMetadataName("Terraria.WorldGen").DeclaringSyntaxReferences[0].SyntaxTree.FilePath)), "Terraria.Localization.Content.en-US.Game.json")), new System.Text.Json.JsonDocumentOptions { CommentHandling = System.Text.Json.JsonCommentHandling.Skip, AllowTrailingCommas = true }).RootElement.GetProperty("Bestiary_FlavorText").EnumerateObject().Select(k => "Bestiary_FlavorText." + k.Name + "\n"));
		r["sacrifices.txt"] = File.ReadAllText(Path.Combine(Path.GetDirectoryName(Path.GetDirectoryName(_c.GetTypeByMetadataName("Terraria.WorldGen").DeclaringSyntaxReferences[0].SyntaxTree.FilePath)), "Terraria.GameContent.Creative.Content.Sacrifices.tsv"));
		r["starts.rs"] = head + "use super::*;\n\n/// Starts every class, in the order of their C# names.\npub fn start(g: &Gen) {\n" + string.Concat(_starts.OrderBy(s => s.clr, StringComparer.Ordinal).Select(s => s.module + "::class_start(g);\n")) + "}\n";
		r["unstarted.txt"] = string.Concat(Unstarted.Select(l => l.Key + "\t" + l.Value.Replace("\n", " ").Replace("\t", " ") + "\n"));
		r["stops.txt"] = string.Concat(Stops.Select(l => l.Key + "\t" + l.Value.Replace("\n", " ").Replace("\t", " ") + "\n"));
		r["left_out.txt"] = string.Concat(Left.Select(l => l.Key + "\t" + l.Value + "\n"));
		return r;
	}

	public Dictionary<string, string> Files()
	{
		const string head = "// @generated by tools/worldgen-translate from the decompiled C#. Do not edit: change the translator or its pass list and run tools/worldgen-translate/run.sh.\n";
		const string uses = "use super::*;\n\n";
		var r = new Dictionary<string, string>();
		foreach (var m in _modules)
		{
			var b = new StringBuilder(head + uses);
			Definitions(m.Key, b);
			foreach (var f in m.Value) b.Append(f.Value).Append('\n');
			r[m.Key + ".rs"] = b.ToString();
		}
		var p = new StringBuilder(r["passes.rs"]);
		p.Append("/// The translated pass of that name.\npub fn native(name: &str) -> Option<crate::run::PassFn> {\nSome(match name {\n" + string.Concat(_passFns.OrderBy(f => _order.FindIndex(o => o.name == f.Key)).Select(f => $"\"{f.Key}\" => {f.Value.Replace("passes::", "")},\n")) + "_ => return None,\n})\n}\n\n");
		p.Append("/// Vanilla's passes in order: name, weight in the progress bar, and the C# condition under which `AddPasses` adds it (empty: always).\npub const ORDER: &[(&str, f64, &str)] = &[\n"
			+ string.Concat(_order.Select(o => $"(\"{o.name}\", {o.weight}, \"{o.condition.Replace("\"", "\\\"")}\"),\n")) + "];\n");
		r["passes.rs"] = p.ToString();
		r["delegates.rs"] = head + uses + "/// The method of that C# name, if it has that type. For delegates in vanilla's data tables.\npub fn find<T: ?Sized + 'static>(name: &str) -> Option<Fun<T>> {\nlet f: Box<dyn std::any::Any> = match name {\n" + string.Concat(_delegates.Select(d => $"\"{d.name}\" => Box::new(Fun::<{d.type.Replace("'a", "'x")}>::Method(\"{d.path}\", Rc::new({d.path}))),\n")) + "_ => return None,\n};\nf.downcast_ref().cloned()\n}\n";
		var (table, calls) = Calls();
		r["calls.txt"] = table;
		r["names.txt"] = Names();
		r["calls.rs"] = head + uses + "/// The shared methods of passes.txt a probe can call (probe.rs): name and parameters.\npub const TABLE: &str = include_str!(\"calls.txt\");\n\n/// Calls the method of that line; the result, then the values of its `out` parameters.\npub fn call(g: &Gen, index: usize, a: &[i32], x: i32, y: i32) -> Vec<i32> {\nmatch index {\n" + calls + "_ => panic!(\"no method {index}\"),\n}\n}\n";
		var g = new StringBuilder(head + "use super::*;\n\n/// What the translated code takes as given: these static fields have these values during every pass.\npub const FACTS: &[(&str, i32)] = &[\n" + string.Concat(Facts.Fixed.OrderBy(f => f.Key, StringComparer.Ordinal).Select(f => $"(\"{f.Key}\", {Convert.ToInt32(f.Value)}),\n")) + "];\n\n/// The whole state of one world generation: the world, the random stream and C#'s static fields. Always shared, never `&mut` (see rt.rs).\npub struct Gen {\npub grid: Grid,\npub rand: Ref<Rand>,\npub loose: LooseTiles,\n/// `Main.GameMode`: 0 classic, 1 expert, 2 master, 3 journey.\npub game_mode: Var<i32>,\n/// The world's seed as a number (`WorldFileData.Seed`).\npub seed: Var<i32>,\n/// The special seeds that are on (`WorldGenerationOptions`).\npub special: crate::given::SpecialSeeds,\n/// Month and day: Christmas and Halloween decide what `Reset` sets up.\npub today: Var<(i32, i32)>,\n/// `WorldFileData.WorldId`, drawn by `Reset`.\npub world_id: Var<i32>,\n/// The place of every NPC in the world, in pixels; no width: a free slot.\npub npc_boxes: Var<Arr<Rectangle>>,\n/// Who lives in the new world, by the same slots.\npub townsfolk: List<Ref<crate::given::Townsperson>>,\npub progress: Progress,\n");
		foreach (string m in _statics.Keys) g.Append($"pub {m}: {m}::Statics,\n");
		g.Append("}\n\nimpl Gen {\n/// An empty world; every static field is zero or null.\npub fn new(width: i32, height: i32) -> Gen {\nlet g = Gen {\ngrid: Grid::new(width, height),\nrand: Ref::new(Rand::new(0)),\nloose: LooseTiles::default(),\ngame_mode: Default::default(),\nseed: Default::default(),\nspecial: Default::default(),\ntoday: Var::new((1, 1)),\nworld_id: Default::default(),\nnpc_boxes: Var::new(Arr::new(200)),\ntownsfolk: List::new(),\nprogress: Progress::default(),\n" + string.Concat(_statics.Keys.Select(m => $"{m}: Default::default(),\n"))
			+ "};\ng.main.max_tiles_x.set(width);\ng.main.max_tiles_y.set(height);\n" + string.Concat(_inits.Select(i => i.Key + ".set(" + i.Value + ");\n")) + "g\n}\n/// Every static field with its C# name.\npub fn visit(&self, f: &mut dyn FnMut(&str, &dyn crate::check::Field)) {\nf(\"Terraria.PortDiag.WorldGenDump.npc\", &self.npc_boxes);\n" + "// `Collision` leaves by-products of its last question in static fields; every question sets them anew, and vanilla's state has none of them.\n" + string.Concat(_statics.Keys.Where(m => m != "collision").Select(m => $"self.{m}.visit(f);\n")) + "}\n}\n");
		r["statics.rs"] = g.ToString();
		r["mod.rs"] = head + "// The C# text decides the shape of this code, not Rust's habits.\n#![allow(unused_mut, unused_variables, unused_assignments, unused_parens, unused_imports, unused_braces, unused_labels, unused_unsafe, unreachable_code, dead_code, arithmetic_overflow)]\n#![allow(clippy::all)]\n\n"
			+ "pub use std::rc::Rc;\npub use crate::progress::Progress;\npub use crate::rt::*;\npub use crate::tile::{Grid, HeldTile, LooseTiles, Tile, TileData, TileRef};\npub use crate::vals::*;\npub use statics::Gen;\n\n" + string.Concat(_modules.Keys.Append("statics").Append("calls").Append("delegates").OrderBy(x => x, StringComparer.Ordinal).Select(m => $"pub mod {m};\n"));
		return r;
	}
}

/// Writes one function body.
sealed class Emit
{
	readonly Translator _t;
	readonly IMethodSymbol _m;
	int _n;
	readonly Dictionary<ILabelSymbol, (string jump, string label)> _jumps = new Dictionary<ILabelSymbol, (string, string)>(SymbolEqualityComparer.Default);
	readonly HashSet<string> _used = new HashSet<string>();

	readonly string _retTy;
	/// Writes a `return` for the place the code stands in: inside a `try` it leaves the closure first.
	Func<string, string> _ret;
	/// Declarations the next statement needs in front of it (`out var x`).
	readonly List<string> _hoist = new List<string>();

	/// The pass whose settings `passConfig` holds; null in methods.
	public string Pass;

	public Emit(Translator t, IMethodSymbol m, string ret = "()", bool init = false)
	{
		_t = t; _m = m; _retTy = ret;
		if (init) { _ret = v => "return"; return; }
		_ret = v => v != null ? "return " + v : m != null && m.MethodKind == MethodKind.Constructor ? (m.ContainingType.IsValueType ? "return this" : "return this_.clone()") : "return";
	}

	public string Value(IOperation op) => Expr(op);
	/// `: this(...)` of a struct: the value the other constructor makes.
	public string Value(IMethodSymbol ctor, IInvocationOperation i) { var args = Args(i.Arguments, out string pre, out string post); return Call(ctor, null, args, i, pre, post); }

	/// `: base(...)` or `: this(...)`.
	public string BaseCall(IInvocationOperation i)
	{
		var args = Args(i.Arguments);
		if (args.Zip(args.Skip(1)).Any(z => z.First.Item1.Ordinal > z.Second.Item1.Ordinal)) throw No(i, "arguments in another order");
		return _t.InitPath(i.TargetMethod, i.Syntax) + "(g, this" + string.Concat(args.Select(a => ", " + a.Item2)) + ");\n";
	}

	public string Body(IBlockOperation b)
	{
		string shared = Capture(b), text = Block(b);
		return "{\n" + shared + text.Substring(2);
	}

	static Unsupported No(IOperation op, string what = null) => new Unsupported(op.Syntax, (what ?? "the construct") + " (" + op.Kind + ")");

	// ---- statements ----

	string Block(IOperation op) => "{\n" + (op is IBlockOperation b ? Sequence(b.Operations) : Stmt(op)) + "}";

	/// Statements in a row. A label splits them: what stands before it goes into a labelled block, and `goto` leaves that block.
	string Sequence(IEnumerable<IOperation> ops)
	{
		var list = ops.ToList();
		int at = list.FindLastIndex(o => o is ILabeledOperation);
		if (at >= 0)
		{
			var l = (ILabeledOperation)list[at];
			string label = "'g" + ++_n;
			_jumps[l.Label] = ("break " + label, label);
			string before = Sequence(list.Take(at)), after = Sequence((l.Operation == null ? Enumerable.Empty<IOperation>() : new[] { l.Operation }).Concat(list.Skip(at + 1)));
			return (_used.Contains(label) ? label + ": {\n" + before + "}\n" : before) + after;
		}
		var b = new StringBuilder();
		// The compiler's time grows much faster than a function's length: a very long body is cut into parts of its own.
		bool cut = Facts.Play && !Staged && list.Count > 1500 && list[0].Parent is IBlockOperation { Parent: IMethodBodyOperation };
		var part = new StringBuilder();
		int held = 0;
		void Flush() { if (held > 0) b.Append("crate::given::apart(|| {\n" + part + "});\n"); part.Clear(); held = 0; }
		foreach (var o in list)
		{
			string s = Stmt(o);
			if (cut && o is IExpressionStatementOperation or ILoopOperation or IConditionalOperation && !o.Descendants().Any(d => d is IReturnOperation))
			{
				part.Append(s);
				if (++held == 150) Flush();
				continue;
			}
			Flush();
			b.Append(s);
			if (Ends(o)) break;
		}
		Flush();
		return b.ToString();
	}

	/// Whether nothing after this statement can run.
	bool Ends(IOperation op)
	{
		switch (op)
		{
			case IReturnOperation or IThrowOperation or IBranchOperation: return true;
			case IBlockOperation b: return !b.Operations.Any(o => o is ILabeledOperation) && b.Operations.Any(Ends);
			case ITryOperation t: return Ends(t.Body) && t.Catches.All(c => Ends(c.Handler));
			case ILockOperation l: return Ends(l.Body);
			case IConditionalOperation c:
				bool? k = Known(c.Condition);
				if (k != null) return k.Value ? Ends(c.WhenTrue) : c.WhenFalse != null && Ends(c.WhenFalse);
				return c.WhenFalse != null && Ends(c.WhenTrue) && Ends(c.WhenFalse);
		}
		return false;
	}

	/// The value of a condition that is decided by the facts of generation, or null.
	static bool Playing(ITypeSymbol t) => t?.ToDisplayString() is "Terraria.Audio.ActiveSound" or "Microsoft.Xna.Framework.Audio.SoundEffectInstance";
	static bool? Known(IOperation op)
	{
		// The bubble over an NPC that the pointer is on: the client asks before it sends a click.
		if (Facts.Play && op is IBinaryOperation { OperatorKind: BinaryOperatorKind.GreaterThan } bb && Bare(bb.LeftOperand) is IFieldReferenceOperation { Field: { Name: "currentNPCShowingChatBubble" } }) return false;
		if (Facts.Play && op is IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals } fs && Bare(fs.LeftOperand) is IInvocationOperation { TargetMethod: { Name: "FindActiveSound" or "GetActiveSound" } }) return true;
		if (Facts.Play && op is IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals } ub && Bare(ub.RightOperand) is IFieldReferenceOperation { Field: { Name: "BestiaryUI" } }) return false;
		if (Facts.Play && op is IPropertyReferenceOperation { Property: { Name: "Open", ContainingType: { Name: "WiresUI" } } } or IFieldReferenceOperation { Field: { Name: "Open", ContainingType: { Name: "WiresUI" } } }) return false;
		if (op.ConstantValue.HasValue) return op.ConstantValue.Value as bool?;
		switch (op)
		{
			case IParenthesizedOperation p: return Known(p.Operand);
			case IFieldReferenceOperation { Field: { IsStatic: true, Type: { SpecialType: SpecialType.System_Boolean } } df } when Facts.Play && df.ContainingType.ToDisplayString() == "Terraria.Testing.DebugOptions":
				// The developers' switches stand as they are declared.
				return df.DeclaringSyntaxReferences[0].GetSyntax() is VariableDeclaratorSyntax { Initializer: { } di } && di.Value.IsKind(SyntaxKind.TrueLiteralExpression);
			case IFieldReferenceOperation f: return Facts.Fixed.TryGetValue(f.Field.ToDisplayString(), out var v) ? v as bool? : null;
			case IUnaryOperation u when u.OperatorKind == UnaryOperatorKind.Not && u.OperatorMethod == null: return !Known(u.Operand);
			case IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals } tq when Facts.Play && IsNull(tq.RightOperand) && Bare(tq.LeftOperand) is IFieldReferenceOperation { Field: { Name: "_tracker" } }: return tq.OperatorKind == BinaryOperatorKind.Equals;
			// No Steam (15b, 2026-12-10).
			case IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals } so when Facts.Play && IsNull(so.RightOperand) && Bare(so.LeftOperand) is IMemberReferenceOperation { Member: { ContainingType: { Name: "SocialAPI" } } }: return so.OperatorKind == BinaryOperatorKind.Equals;
			// No sound plays here: the client plays them.
			case IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals } sq when Facts.Play && Playing(Bare(sq.LeftOperand).Type) && IsNull(sq.RightOperand) && Pure(Bare(sq.LeftOperand)): return sq.OperatorKind == BinaryOperatorKind.Equals;
			case IBinaryOperation b:
				if (b.OperatorKind is BinaryOperatorKind.ConditionalAnd or BinaryOperatorKind.ConditionalOr)
				{
					bool stop = b.OperatorKind == BinaryOperatorKind.ConditionalOr;
					bool? l = Known(b.LeftOperand), r = Known(b.RightOperand);
					if (l == stop || (r == stop && Pure(b.LeftOperand))) return stop;
					return l == !stop ? r : null;
				}
				if (b.OperatorKind is BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals && IsNull(b.RightOperand) && (Strip(b.LeftOperand).Type?.ToDisplayString() == "Terraria.WorldBuilding.GenerationProgress" || Strip(b.LeftOperand) is IFieldReferenceOperation pf && Facts.Present.Contains(pf.Field.ToDisplayString()))) return b.OperatorKind == BinaryOperatorKind.NotEquals;
				if (b.OperatorKind is BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals && Number(b.LeftOperand) is int x && Number(b.RightOperand) is int y) return (x == y) == (b.OperatorKind == BinaryOperatorKind.Equals);
				return null;
		}
		return null;
	}
	static int? Number(IOperation op) => op.ConstantValue.HasValue ? op.ConstantValue.Value as int? : op is IFieldReferenceOperation f && Facts.Fixed.TryGetValue(f.Field.ToDisplayString(), out var v) ? v as int? : null;

	bool Beginning => _m?.MethodKind == MethodKind.StaticConstructor || Staged;
	/// The start of the program: every statement is a stage of its own, and one that reaches code of a later step is reported and skipped.
	bool Staged => Facts.Play && _m != null && Translator.IsStage(_m);
	string Stage(IOperation op) => "\"" + Translator.PlayName(_m) + " " + (op.Syntax.GetLocation().GetLineSpan().StartLinePosition.Line + 1) + "\"";
	/// Making this value does nothing but make it.
	/// A picture of the bestiary window: the client's.
	static bool Icon(IOperation v) { while (v is IConversionOperation c) v = c.Operand; return v is IObjectCreationOperation && v.Type.ToDisplayString() is "Terraria.GameContent.Bestiary.UnlockableNPCEntryIcon" or "Terraria.GameContent.Bestiary.CustomEntryIcon"; }
	static bool OnlyMakes(IOperation op) => op.DescendantsAndSelf().All(o => (o is not (IInvocationOperation or IAssignmentOperation or IIncrementOrDecrementOperation) || o is ISimpleAssignmentOperation { Parent: IObjectOrCollectionInitializerOperation }) && !(o is IObjectCreationOperation n && !Facts.IsCut(n.Type) && Translator.IsSource(n.Type) && !n.Constructor.IsImplicitlyDeclared));
	/// A value of a client's window that the game sets.
	static bool Window(IOperation op) => op is IMemberReferenceOperation { Member: { IsStatic: true } m } && m.ToDisplayString() is "Terraria.Graphics.Capture.CaptureManager.Active" or "Terraria.UI.Gamepad.UILinkPointNavigator.CurrentPage" or "Terraria.UI.Gamepad.UILinkPointNavigator.Shortcuts.INFOACCCOUNT" or "Terraria.UI.Gamepad.UILinkPointNavigator.Shortcuts.BUILDERACCCOUNT" || op is IPropertyReferenceOperation { Property: { Name: "Active" } } a && a.Property.ContainingType.Name == "CaptureManager";
	/// A field of the window, or something only a client shows: the state has neither.
	static bool Shown(IOperation op) => op switch
	{
		IArrayElementReferenceOperation a => a.Indices.All(Pure) && (Shown(a.ArrayReference) || a.ArrayReference is IFieldReferenceOperation { Instance: null } && Client.Contains(a.Type.ToDisplayString())),
		IFieldReferenceOperation f => Client.Contains(f.Field.ContainingType.ToDisplayString()) && (f.Instance == null || Pure(f.Instance)) || !f.Field.IsStatic && f.Field.Name != "DiscoStyle" && f.Field.ContainingType.ToDisplayString() == "Terraria.Main" && Pure(f.Instance),
		_ => false,
	};
	static readonly HashSet<string> Client = new HashSet<string> { "Terraria.Rain", "Terraria.CombatText", "Terraria.PopupText" };
	bool LeftOut(IOperation op) => Facts.Play && op is IFieldReferenceOperation { Field: var f, Instance: null or IInstanceReferenceOperation } && _t.Left.ContainsKey(Translator.CsName(f.ContainingType) + "." + f.Name);
	/// A statement the translator does not know stops the running game there and nowhere else (world generation has no such statements).
	string Stmt2(IOperation op)
	{
		if (!Facts.Play) return Stmt1(op);
		var ret = _ret; bool idle = _idle; int access = _access.Count; var jumps = new Dictionary<ILabelSymbol, (string jump, string label)>(_jumps, SymbolEqualityComparer.Default);
		try
		{
			string done = Stmt1(op);
			if (!Staged || op.Parent is not IBlockOperation { Parent: IMethodBodyOperation } || done == "" || op.Descendants().Any(o => o is IReturnOperation)) return done;
			if (op is IExpressionStatementOperation or ILoopOperation or IConditionalOperation) return "g.starting(" + Stage(op) + ", || {\n" + done + "});\n";
			// `T x = value;`: without its value x stays empty.
			if (op is IVariableDeclarationGroupOperation && System.Text.RegularExpressions.Regex.Match(done, @"^(let mut \w+: [^=]+ = )(.*);\n$", System.Text.RegularExpressions.RegexOptions.Singleline) is { Success: true } dm) return dm.Groups[1].Value + "g.trying(" + Stage(op) + ", || " + dm.Groups[2].Value + ");\n";
			return done;
		}
		catch (Unsupported e) when (op is not (IBlockOperation or ILabeledOperation or IBranchOperation))
		{
			_ret = ret; _idle = idle; while (_access.Count > access) _access.Pop();
			_jumps.Clear(); foreach (var j in jumps) _jumps[j.Key] = j.Value;
			string what = "cut(" + SymbolDisplay.FormatLiteral("not translated: " + e.Message, true) + ")", s;
			if (op is IVariableDeclarationGroupOperation or IUsingDeclarationOperation)
			{
				if (op is not IVariableDeclarationGroupOperation g || g.Declarations.Any(d => d.Declarators.Any(v => v.Symbol.IsRef))) throw;
				s = string.Concat(g.Declarations.SelectMany(d => d.Declarators).Select(v => _shared.Contains(v.Symbol) ? "let " + Translator.VarName(v.Symbol) + ": Rc<Var<" + _t.Type(v.Symbol.Type, v.Syntax) + ">> = " + what + ";\n" : "let mut " + Translator.VarName(v.Symbol) + ": " + _t.Type(v.Symbol.Type, v.Syntax) + " = " + what + ";\n"));
			}
			else s = op is IReturnOperation { ReturnedValue: { } } ? _ret(what) + ";\n" : what.Replace("cut(", "cut::<()>(") + ";\n";
			// A static constructor goes on without the statement; the check names it.
			if (Beginning) s = System.Text.RegularExpressions.Regex.Replace(s, @"cut(::<\(\)>)?\((""(\\.|[^""\\])*"")\)", "g.unmade$1($2)");
			foreach (var d in op.DescendantsAndSelf().OfType<IDeclarationExpressionOperation>()) Hoist(d);
			_t.Stops[(_m == null ? "?" : Translator.PlayName(_m)) + " " + (op.Syntax.GetLocation().GetLineSpan().StartLinePosition.Line + 1)] = e.Message;
			return s;
		}
	}
	string Stmt(IOperation op)
	{
		int mark = _hoist.Count;
		string s = Stmt2(op);
		if (_hoist.Count == mark) return s;
		string pre = string.Concat(_hoist.Skip(mark));
		_hoist.RemoveRange(mark, _hoist.Count - mark);
		return pre + s;
	}

	string Stmt1(IOperation op)
	{
		if (Log(op)) return "";
		switch (op)
		{
			case IConditionalOperation { Condition: IBinaryOperation { OperatorKind: BinaryOperatorKind.NotEquals } en } ce when Facts.Play && Strip(en.LeftOperand) is IEventReferenceOperation { Event: { IsStatic: true } ev } && IsNull(en.RightOperand) && _t.Subscribers(ev, ce.Syntax).Count > 0: return Stmt1(ce.WhenTrue);
			case IConditionalOperation { Condition: IBinaryOperation { OperatorKind: BinaryOperatorKind.NotEquals } en, WhenFalse: null } when Facts.Play && Strip(en.LeftOperand) is IEventReferenceOperation { Event: { IsStatic: false, ContainingNamespace: { Name: "Achievements" } } aev }: return "crate::achievements::" + Translator.Snake(aev.Name) + "(g, " + (aev.Name == "OnAchievementCompleted" ? "&achievement" : "this") + ");\n";
			// Nothing is recorded or replayed.
			case IExpressionStatementOperation { Operation: IConditionalAccessOperation { Operation: { Type: { Name: "StateSnapshot" } } } }: return "";
			case IBlockOperation b: return Block(b) + "\n";
			case IEmptyOperation: return "";
			// The boss of several parts is registered; its text is asked for when it is shown.
			case IExpressionStatementOperation { Operation: ISimpleAssignmentOperation { Target: IMemberReferenceOperation { Member: { Name: "Name" }, Instance: IInvocationOperation { TargetMethod: { Name: "RegisterCompositeTypeBoss" } } boss } } }: return Expr(boss) + ";\n";
			case IVariableDeclarationGroupOperation g: return string.Concat(g.Declarations.SelectMany(d => d.Declarators.Select(v => Declare(v, v.Initializer ?? d.Initializer))));
			case IExpressionStatementOperation e: return Effect(e.Operation);
			case IReturnOperation r: return _ret(r.ReturnedValue == null ? null : Expr(r.ReturnedValue)) + ";\n";
			// The ghost out of a broken tombstone. In journey mode the players' slider for spawn rates changes its chance; before anybody plays that slider stands at 1.
			case IConditionalOperation cj when !Facts.Play && cj.Syntax is IfStatementSyntax && cj.Condition.Syntax.ToString() == "Main.IsJourneyMode" && cj.WhenTrue.Syntax.ToString().Contains("power.GetRemappedSliderValueFor("): return "";
			case IConditionalOperation cj when !Facts.Play && cj.WhenFalse == null && cj.Condition.Syntax.ToString().Contains("NPC.CountNPCS(316)") && cj.WhenTrue.Syntax.ToString().Contains("NPC.SpawnOnPlayer(player.whoAmI, 316, "): _t.NpcSlots(cj.Syntax); return "if " + Expr(cj.Condition) + " {\ncrate::given::spawn_ghost(g);\n}\n";
			case IConditionalOperation c:
				bool? known = Known(c.Condition);
				if (known != null) return known.Value ? Stmt1(c.WhenTrue) : c.WhenFalse == null ? "" : Stmt1(c.WhenFalse);
				string cond = Expr(c.Condition), yes = Block(c.WhenTrue);
				if (c.WhenFalse == null || (c.WhenFalse is IConditionalOperation ec && Known(ec.Condition) == false && ec.WhenFalse == null)) return "if " + cond + " " + yes + "\n";
				return "if " + cond + " " + yes + " else " + (c.WhenFalse is IConditionalOperation e2 && Known(e2.Condition) == null ? Stmt1(c.WhenFalse).TrimEnd() : Block(c.WhenFalse)) + "\n";
			// The two secret seeds that put someone else in the place of the people who are there.
			case IForLoopOperation f when !Facts.Play && f.Body.Syntax.ToString() is var text && text.Contains("].position = Main.npc["):
				_t.NpcSlots(f.Syntax);
				if (text.Contains(".active && ") && text.Contains(".townNPC && ") && text.Contains(".type != 37)") && text.Contains(", 37);")) return "crate::given::replace_people(g, 37, |kind| kind != 37);\n";
				if (text.Contains("if (Main.npc[k].type == 22)") && text.Contains(", 142);")) return "crate::given::replace_people(g, 142, |kind| kind == 22);\n";
				throw No(f);
			// `NewNPC` or a meteor asks whether somebody stands there.
			case IForLoopOperation f when !Facts.Play && f.Body.Syntax.ToString() is var text && text.Contains("new Rectangle((int)Main.npc[l].position.X, (int)Main.npc[l].position.Y, Main.npc[l].width, Main.npc[l].height)") && text.Contains("rectangle.Intersects(value2)") && text.Contains("return false;"):
				return "if crate::given::someone_in(g, rectangle) {\n" + _ret("false") + ";\n}\n";
			case IForLoopOperation f: return "{\n" + string.Concat(f.Before.Select(Stmt)) + Loop(f, f.Condition, f.Body, string.Concat(f.AtLoopBottom.Select(Stmt)), true) + "}\n";
			case IWhileLoopOperation w:
				if (w.ConditionIsUntil) throw No(op);
				return Loop(w, w.Condition, w.Body, "", w.ConditionIsTop);
			case IForEachLoopOperation e: return ForEach(e);
			case IUsingOperation { Resources: IVariableDeclarationGroupOperation ug } us when ug.Declarations.All(x => x.Declarators.All(y => Translator.IsEnumerator(y.Symbol.Type) || Facts.IsStream(y.Symbol.Type))): return "{\n" + Stmt1(ug) + Block(us.Body) + "\n}\n";
			// `using (Main.SwapRandom(key))`: the guard puts the stream before back when the block ends, however it ends.
			case IUsingOperation { Resources: IInvocationOperation { TargetMethod: { Name: "SwapRandom" } } sr } us when Facts.Play: return "{\nlet _swapped = g.swapped(&" + Expr(sr.Arguments[0].Value) + ");\n" + Block(us.Body) + "\n}\n";
			case IUsingDeclarationOperation u when u.DeclarationGroup.Declarations.All(x => x.Declarators.All(y => Translator.IsEnumerator(y.Symbol.Type) || Facts.IsStream(y.Symbol.Type))): return Stmt1(u.DeclarationGroup);
			case ISwitchOperation s: return Switch(s);
			case IBranchOperation b:
				if (!_jumps.TryGetValue(b.Target, out var j)) throw No(op, "a goto");
				_used.Add(j.label);
				return j.jump + ";\n";
			case IThrowOperation t: return "throw(\"" + (t.Exception is IConversionOperation x ? x.Operand.Type.Name : t.Exception?.Type?.Name ?? "rethrow") + "\");\n";
			// The rest of the block stands under the guard, which puts the old player back.
			case IUsingOperation { Resources: IInvocationOperation { TargetMethod: { Name: "DefaultAssignNewItemsToPlayer" } } dr } us when Facts.Play: return "{\nlet _assigned = crate::given::assign_new_items(g, " + Expr(dr.Arguments[0].Value) + ");\n" + Block(us.Body) + "\n}\n";
			case ILockOperation k: return Block(k.Body) + "\n";
			case ITryOperation t: return Try(t);
			case ILabeledOperation l: return Block(op.Parent is IBlockOperation ? throw No(op, "a label") : l);
		}
		throw No(op, "the statement");
	}

	/// A line for the console or the crash log.
	static bool Log(IOperation o) => Facts.Play && (o is IExpressionStatementOperation { Operation: IInvocationOperation { TargetMethod: { Name: "WriteLine" } w } } && w.ContainingType.ToDisplayString() == "System.Console" || o is IUsingOperation { Resources: IVariableDeclarationGroupOperation g } && g.Declarations.All(d => d.Declarators.All(v => v.Symbol.Type.ToDisplayString() == "System.IO.StreamWriter"))
		// A clock whose time nobody reads.
		|| o is IExpressionStatementOperation { Operation: IInvocationOperation { TargetMethod: { Name: "Start" }, Instance: IObjectCreationOperation sw } } && sw.Type.ToDisplayString() == "System.Diagnostics.Stopwatch");
	/// `try { } catch { }`: the body is a closure that says how it ended. The locals it changes stay changed when it throws, as in C#.
	static bool Outer(ILocalReferenceOperation l, ITryOperation t) => !t.Descendants().OfType<IVariableDeclaratorOperation>().Any(d => SymbolEqualityComparer.Default.Equals(d.Symbol, l.Local));
	string Try(ITryOperation t)
	{
		// The guard does it when the block ends, however it ends. What it does uses none of the block's variables.
		if (Facts.Play && t.Finally != null && t.Catches.Length == 0 && !t.Finally.Descendants().Any(o => o is ILocalReferenceOperation { Parent: not IArgumentOperation } l && !Outer(l, t))) return "{\nlet _finally = crate::given::finally(|| {\n" + Sequence(t.Finally.Operations) + "});\n" + Sequence(t.Body.Operations) + "}\n";
		if (t.Finally != null || t.Catches.Length != 1) throw No(t, "a try with finally or several catches");
		var c = t.Catches[0];
		// `catch (Exception e)` that only writes e to a log. Of the kinds of exceptions the files' code catches one by its class.
		bool logged = Facts.Play && c.Filter == null && c.ExceptionDeclarationOrExpression is IVariableDeclaratorOperation ev && !c.Handler.Operations.Where(o => !Log(o)).SelectMany(o => o.DescendantsAndSelf()).Any(o => o is ILocalReferenceOperation { Parent: not IArgumentOperation } l && SymbolEqualityComparer.Default.Equals(l.Local, ev.Symbol));
		string caught = c.ExceptionDeclarationOrExpression is IVariableDeclaratorOperation cv && c.Handler.DescendantsAndSelf().Any(o => o is ILocalReferenceOperation { Parent: IArgumentOperation } l && SymbolEqualityComparer.Default.Equals(l.Local, cv.Symbol)) ? "{\nlet " + Translator.VarName(cv.Symbol) + " = Cut;\n" : null;
		string only = Facts.Play && c.ExceptionType?.ToDisplayString() is "System.FormatException" or "System.IndexOutOfRangeException" ? c.ExceptionType.Name : null;
		if (c.Filter != null || c.ExceptionDeclarationOrExpression != null && !logged || only == null && !(c.ExceptionType == null || c.ExceptionType.ToDisplayString() is "System.Exception" or "object")) throw No(c, "a catch that looks at the exception");
		int n = ++_n;
		var outer = new Dictionary<ILabelSymbol, (string jump, string label)>(_jumps, SymbolEqualityComparer.Default);
		var ret = _ret;
		int k = 0;
		var marks = new List<(string mark, string jump, string label)>();
		foreach (var e in outer) { string mark = $"t{n}:{k}"; marks.Add((mark, e.Value.jump, e.Value.label)); _jumps[e.Key] = ($"return Flow::Jump({k})", mark); k++; }
		bool returns = false;
		_ret = v => { returns = true; return "return Flow::Return(" + (v ?? "()") + ")"; };
		string body = Sequence(t.Body.Operations);
		_ret = ret;
		foreach (var e in outer) _jumps[e.Key] = e.Value;
		string arms = "";
		if (returns) arms += "Some(Flow::Return(v_)) => { " + _ret(_retTy == "()" ? null : "v_") + "; }\n";
		for (int i = 0; i < k; i++) if (_used.Contains(marks[i].mark)) { _used.Add(marks[i].label); arms += $"Some(Flow::Jump({i})) => {{ {marks[i].jump}; }}\n"; }
		return "match " + (only == null ? "attempt(" : "attempt_of(\"" + only + "\", ") + "|| -> Flow<" + _retTy + "> {\n" + body + "Flow::Next\n}) {\n" + arms + (Ends(t.Body) ? "Some(_) => unreachable!(),\n" : "Some(_) => {}\n") + "None => " + caught + Block(c.Handler) + (caught == null ? "" : "\n}") + "\n}\n";
	}

	static bool SelfSet(ISimpleAssignmentOperation a) => a.Target is ILocalReferenceOperation { Local: { IsRef: true } t } && a.Value is ILocalReferenceOperation v && SymbolEqualityComparer.Default.Equals(t, v.Local);
	string Declare(IVariableDeclaratorOperation v, IVariableInitializerOperation init)
	{
		// `ref int r = ref a[6]; r = r;`: what the decompiler makes of `a[6] += 0`. Any other use of such a name does not compile.
		if (Facts.Play && v.Symbol.IsRef && v.Parent?.Parent?.Parent is IBlockOperation rb && rb.Descendants().OfType<ILocalReferenceOperation>().Where(l => SymbolEqualityComparer.Default.Equals(l.Local, v.Symbol)).All(l => l.Parent is ISimpleAssignmentOperation ra && SelfSet(ra))) return "";
		// `ref Rectangle r = ref legFrame`: another name for the place.
		if (Facts.Play && v.Symbol.IsRef && init != null && init.Value is IFieldReferenceOperation && Pure(init.Value)) { _alias[v.Symbol] = init.Value; return ""; }
		if (v.Symbol.IsRef) throw No(v, "a ref local");
		if (Facts.Play && init?.Value is ISimpleAssignmentOperation { Target: ILocalReferenceOperation own } twice && SymbolEqualityComparer.Default.Equals(own.Local, v.Symbol)) return "let mut " + Translator.VarName(v.Symbol) + ": " + _t.Type(v.Symbol.Type, v.Syntax) + " = " + Expr(twice.Value) + ";\n";
		if (Facts.IsInert(v.Symbol.Type)) return "let mut " + Translator.VarName(v.Symbol) + " = Cut;\n";
		if (_shared.Contains(v.Symbol)) return "let " + Translator.VarName(v.Symbol) + ": Rc<Var<" + _t.Type(v.Symbol.Type, v.Syntax) + ">> = Rc::new(Var::new(" + (init == null ? "Default::default()" : Expr(init.Value)) + "));\n";
		return "let mut " + Translator.VarName(v.Symbol) + ": " + _t.Type(v.Symbol.Type, v.Syntax) + " = " + (init == null ? "Default::default()" : Expr(init.Value)) + ";\n";
	}

	string Loop(ILoopOperation l, IOperation cond, IOperation body, string bottom, bool top)
	{
		int n = ++_n;
		string exit = "'l" + n, next = "'c" + n;
		bool plain = bottom == "" && top;
		_jumps[l.ExitLabel] = ("break " + exit, exit);
		_jumps[l.ContinueLabel] = plain ? ("continue " + exit, exit) : ("break " + next, next);
		string b = Block(body);
		if (_used.Contains(next)) b = "{\n" + next + ": " + b + "\n" + bottom + "}";
		else if (bottom != "") b = b.Substring(0, b.Length - 1) + bottom + "}";
		bool always = cond == null || (cond.ConstantValue.HasValue && Equals(cond.ConstantValue.Value, true));
		if (!top) b = b.Substring(0, b.Length - 1) + (always ? "" : "if !" + Expr(cond) + " {\nbreak;\n}\n") + "}";
		return (_used.Contains(exit) ? exit + ": " : "") + (top && !always ? "while " + Expr(cond) + " " : "loop ") + b + "\n";
	}

	string ForEach(IForEachLoopOperation e)
	{
		var src = e.Collection is IConversionOperation c && c.IsImplicit ? c.Operand : e.Collection;
		if (Facts.Play && src is IPropertyReferenceOperation { Property: { Name: "Values" }, Instance: { } vm } && Kind(vm.Type) == "Map" && e.LoopControlVariable is IVariableDeclaratorOperation vv)
		{
			int k = ++_n;
			_jumps[e.ExitLabel] = ("break 'l" + k, "'l" + k);
			_jumps[e.ContinueLabel] = ("continue 'l" + k, "'l" + k);
			return "'l" + k + ": for e_ in " + Expr(vm) + ".to_list().to_vec() {\nlet mut " + Translator.VarName(vv.Symbol) + " = e_.value;\n" + Block(e.Body) + "\n}\n";
		}
		var srcType = Translator.ListBase(src.Type) ?? src.Type;
		if (Facts.Play && src is IPropertyReferenceOperation { Property: { Name: "Keys" }, Instance: { } km } && Kind(km.Type) == "Map" && e.LoopControlVariable is IVariableDeclaratorOperation kv)
		{
			int k = ++_n;
			_jumps[e.ExitLabel] = ("break 'l" + k, "'l" + k);
			_jumps[e.ContinueLabel] = ("continue 'l" + k, "'l" + k);
			return "'l" + k + ": for e_ in " + Expr(km) + ".to_list().to_vec() {\nlet mut " + Translator.VarName(kv.Symbol) + " = e_.key;\n" + Block(e.Body) + "\n}\n";
		}
		bool list = IsListType(srcType);
		if (Kind(src.Type) is "Set" or "Map" || Facts.Play && Kind(src.Type) == "Queue" || Translator.IsSequence(srcType)) list = true;
		if (!list && !(src.Type is IArrayTypeSymbol a && a.Rank == 1)) throw No(e, "foreach over " + src.Type.ToDisplayString());
		if (!(e.LoopControlVariable is IVariableDeclaratorOperation v)) throw No(e);
		int n = ++_n;
		_jumps[e.ExitLabel] = ("break 'l" + n, "'l" + n);
		_jumps[e.ContinueLabel] = ("continue 'l" + n, "'l" + n);
		string b = Block(e.Body);
		string item = list ? $"s{n}_.get(i{n}_)" : $"s{n}_.at(i{n}_ as usize).get()";
		if (!SymbolEqualityComparer.Default.Equals(v.Symbol.Type, Kind(src.Type) == "Map" ? v.Symbol.Type : list ? ((INamedTypeSymbol)srcType).TypeArguments[0] : ((IArrayTypeSymbol)src.Type).ElementType)) throw No(e, "foreach with a conversion");
		return $"{{\nlet s{n}_ = {(Translator.ListBase(src.Type) != null ? ListOf(src, false) : Expr(src))}{(Kind(src.Type) is "Set" or "Map" or "Queue" ? ".to_list()" : "")};\n" + (_used.Contains("'l" + n) ? $"'l{n}: " : "") + $"for i{n}_ in 0..s{n}_.{(list ? "count" : "len")}() {{\nlet mut {Translator.VarName(v.Symbol)}: {_t.Type(v.Symbol.Type, e.Syntax)} = {item};\n{b.Substring(2)}\n}}\n";
	}

	string Switch(ISwitchOperation s)
	{
		int n = ++_n;
		string label = "'s" + n;
		_jumps[s.ExitLabel] = ("break " + label, label);
		var arms = new List<string>(); string dflt = "_ => {}\n";
		bool words = Facts.Play && s.Value.Type.SpecialType == SpecialType.System_String;
		if (Translator_Prim(s.Value.Type) == null && !words) throw No(s, "a switch on " + s.Value.Type.ToDisplayString());
		// `goto case`: the match runs again with that value.
		string again = "'s" + ++_n;
		foreach (var sec in s.Cases) foreach (var c in sec.Clauses) if (c.Label != null && c is ISingleValueCaseClauseOperation gv && !words) _jumps[c.Label] = ("{ w" + n + "_ = " + Literal(gv.Value.ConstantValue.Value, s.Value.Type, gv) + "; continue " + again + "; }", again);
		foreach (var sec in s.Cases)
		{
			var body = sec.Body.SelectMany(b => b is IBlockOperation bl && sec.Body.Length == 1 ? bl.Operations.AsEnumerable() : new[] { b }).ToList();
			if (body.Count > 0 && body.Last() is IBranchOperation br && SymbolEqualityComparer.Default.Equals(br.Target, s.ExitLabel)) body.RemoveAt(body.Count - 1);
			string text = "{\n" + Sequence(body) + "}\n";
			if (sec.Clauses.Any(c => c is IDefaultCaseClauseOperation)) { dflt = "_ => " + text; continue; }
			arms.Add(string.Join(" | ", sec.Clauses.Select(c =>
			{
				var v = c is ISingleValueCaseClauseOperation sv ? sv.Value : c is IPatternCaseClauseOperation pc && pc.Guard == null && pc.Pattern is IConstantPatternOperation cp ? cp.Value : throw No(c, "a case");
				return words ? v.ConstantValue.Value is string w ? "Some(" + SymbolDisplay.FormatLiteral(w, true) + ")" : "None" : Literal(v.ConstantValue.Value, s.Value.Type, v);
			})) + " => " + text);
		}
		if (_used.Contains(again))
		{
			if (words) throw No(s, "a goto between texts");
			string lm = "match w" + n + "_ {\n" + string.Concat(arms) + dflt + "}";
			return "{\nlet mut w" + n + "_ = " + Expr(s.Value) + ";\n" + again + ": loop {\n" + (_used.Contains(label) ? label + ": {\n" + lm + "\n}" : lm) + "\nbreak;\n}\n}\n";
		}
		string m = "match " + Expr(s.Value) + (words ? ".0.as_deref()" : "") + " {\n" + string.Concat(arms) + dflt + "}";
		return _used.Contains(label) ? label + ": {\n" + m + "\n}\n" : m + "\n";
	}

	static string Translator_Prim(ITypeSymbol t)
	{
		if (t.TypeKind == TypeKind.Enum) t = ((INamedTypeSymbol)t).EnumUnderlyingType;
		return t.SpecialType switch
		{
			SpecialType.System_Boolean => "bool", SpecialType.System_Byte => "u8", SpecialType.System_SByte => "i8", SpecialType.System_Int16 => "i16", SpecialType.System_UInt16 => "u16", SpecialType.System_Char => "u16",
			SpecialType.System_Int32 => "i32", SpecialType.System_UInt32 => "u32", SpecialType.System_Int64 => "i64", SpecialType.System_UInt64 => "u64", SpecialType.System_Single => "f32", SpecialType.System_Double => "f64", _ => null,
		};
	}

	/// An expression whose value is not used.
	string Effect(IOperation op)
	{
		if (Facts.Play && op is IInvocationOperation { TargetMethod: { Name: "Assert", ContainingType: { Name: "Invariant" } } } sure)
		{
			// Only the claim is dropped: a call in it that does work is still made (CraftingRequests.Consume).
			IOperation work = sure.Descendants().OfType<IInvocationOperation>().FirstOrDefault(x => x.TargetMethod.Name == "Consume");
			return work == null ? "" : Effect(work);
		}
		switch (op)
		{
			// Nothing reads a field the state leaves out.
			case ISimpleAssignmentOperation a when LeftOut(a.Target) && OnlyMakes(a.Value): return "";
			case IInvocationOperation { TargetMethod: { Name: "Add" } } a when LeftOut(a.Instance) && !Translator.IsSource(a.TargetMethod.ContainingType) && a.Arguments.All(x => OnlyMakes(x.Value)): return "";
			case ISimpleAssignmentOperation a when Facts.Play && Shown(a.Target) && OnlyMakes(a.Value): return "";
			case ISimpleAssignmentOperation a when Facts.Play && Shown(a.Target): return Effects(new[] { a.Value });
			// Where an event is raised, its subscribers are called by name (`Subscribers`).
			case IEventAssignmentOperation { Adds: true, EventReference: IEventReferenceOperation { Event: { IsStatic: true } } } when Facts.Play: return "";
			case IEventAssignmentOperation when Beginning: return "";
			// The events of achievements and their conditions have one listener each: who holds them (crate::achievements). The trackers only repeat the progress for the menu and Steam.
			case IEventAssignmentOperation { EventReference: IEventReferenceOperation { Event: { ContainingNamespace: { Name: "Achievements" } } } } when Facts.Play: return "";
			// The server forgets what each player has of the world, and sends it again: an event.
			case ISimpleAssignmentOperation a when Facts.Play && SelfSet(a): return "";
			case IEventAssignmentOperation { Adds: true, EventReference: IEventReferenceOperation er } ea when Facts.Play && Translator.KeptEvent(er.Event): return "{\nlet e_: " + _t.Type(er.Event.Type, op.Syntax) + " = " + Expr(ea.HandlerValue) + ";\nlet at_ = &" + PlaceOf(er).Text + ";\nif !at_.get().is_null() {\ncut::<()>(\"an event with two subscribers\");\n}\nat_.set(e_);\n}\n";
			case ISimpleAssignmentOperation { Target: IFieldReferenceOperation { Field: var icon }, Value: var v } when Facts.Play && Icon(v) && _t.Left.ContainsKey(Translator.CsName(icon.ContainingType) + "." + icon.Name): return "";
			case ISimpleAssignmentOperation a: return Assign(a, false);
			case ICompoundAssignmentOperation { OperatorKind: BinaryOperatorKind.Add, Type: { SpecialType: SpecialType.System_String } } a when a.Value.Type?.SpecialType == SpecialType.System_String && PlaceOf(a.Target) is Place { Pure: true } sp: return Store(sp, "crate::given::join(&[&" + Load(sp) + ", &" + Expr(a.Value) + "])");
			case ICompoundAssignmentOperation a: return Compound(a, false);
			case IIncrementOrDecrementOperation a: return Increment(a, false);
		}
		return Expr(op) + ";\n";
	}

	// ---- the engine boundary ----

	// A write to something outside, and a question to it.
	string Cut0(IOperation op, string name) { Note(op, name); return "cut::<()>(\"" + name + "\");\n"; }
	string CutBool(IOperation op, string name) { Note(op, name); return "cut::<bool>(\"" + name + "\")"; }
	void Note(IOperation op, string name) { if (Facts.Play) _t.Stops[(_m == null ? "?" : Translator.PlayName(_m)) + " " + (op.Syntax.GetLocation().GetLineSpan().StartLinePosition.Line + 1)] = "outside: " + name; }
	/// The rest of the program stops here if it is ever reached.
	string Cut(IOperation op, string name)
	{
		foreach (var d in op.DescendantsAndSelf().OfType<IDeclarationExpressionOperation>()) Hoist(d);
		if (Facts.Play) _t.Stops[(_m == null ? "?" : Translator.PlayName(_m)) + " " + (op.Syntax.GetLocation().GetLineSpan().StartLinePosition.Line + 1)] = "outside: " + name;
		string t = op.Type == null || op.Type.SpecialType == SpecialType.System_Void ? "()" : _t.Type(op.Type, op.Syntax);
		return "cut::<" + t + ">(\"" + name.Replace("Terraria.", "").Split('(')[0] + "\")";
	}

	static IOperation Instance(IOperation op) => op switch { IMemberReferenceOperation m => m.Instance, IArrayElementReferenceOperation a => a.ArrayReference, IInvocationOperation i => i.Instance, _ => null };
	static bool TouchesCut(IOperation op) => op is IMemberReferenceOperation m && Facts.IsCutMember(m.Member) || !Setting(op) && Instance(op) is IOperation i && !Setting(i) && (Facts.IsCut(i.Type) || TouchesCut(i));
	/// A member of a local or a parameter that holds something only a client shows.
	static bool Rootless(IOperation op) { while (op is IMemberReferenceOperation { Instance: { } i }) op = i; return op is ILocalReferenceOperation or IParameterReferenceOperation && Facts.IsCut(op.Type); }
	/// The generator's configuration is read while translating.
	static bool Setting(IOperation op) => op is IInvocationOperation { TargetMethod: { Name: "Get" or "CreateBiome" } m } && m.ContainingType.Name is "GameConfiguration" or "WorldGenConfiguration";
	static bool TouchesScratch(IOperation op) => Instance(op) is IOperation i && (Facts.Scratch(i.Type) || TouchesScratch(i));

	string Hoist(IDeclarationExpressionOperation d)
	{
		if (!(d.Expression is ILocalReferenceOperation l)) throw No(d);
		if (_shared.Contains(l.Local)) throw No(d, "an out variable that a lambda changes");
		string n = Translator.VarName(l.Local), text = "let mut " + n + ": " + _t.Type(l.Local.Type, d.Syntax) + " = Default::default();\n";
		if (!_hoist.Contains(text)) _hoist.Add(text);
		return n;
	}

	/// The parts of `ops` that do something, for a call that is left out.
	string Effects(IEnumerable<IOperation> ops)
	{
		bool was = _idle;
		_idle = true;
		string r = string.Concat(ops.Where(o => !Pure(o)).Select(o => "let _ = " + Expr(o) + ";\n"));
		_idle = was;
		return r;
	}
	/// What finding a spare dust does on the way: `Main.dust[Dust.NewDust(...)]` computes the arguments, and they can draw random numbers.
	string ScratchEffects(IOperation op) => op switch
	{
		IMemberReferenceOperation m => m.Instance == null ? "" : ScratchEffects(m.Instance),
		IArrayElementReferenceOperation a => ScratchEffects(a.ArrayReference) + Effects(a.Indices),
		_ => Effects(new[] { op }),
	};
	/// The value being computed goes nowhere, so what it reads from a spare dust does not matter.
	bool _idle;

	// ---- places ----

	/// Something that can be read and written. Var: `Text` is an expression for a `&Var<T>`; otherwise it is a Rust place.
	sealed class Place { public string Text; public bool Var; public string Field; public Func<string> Get; public Func<string, string> Set; public bool Pure = true; public ITypeSymbol Type; }

	static bool Pure(IOperation op) => op == null || !op.DescendantsAndSelf().Any(o => (o is IInvocationOperation i && !PureCall(i)) || (o is IObjectCreationOperation n && !(n.Type.IsValueType && !Translator.IsSource(n.Type))) || o is IAssignmentOperation || o is IIncrementOrDecrementOperation || o is IObjectCreationOperation || o is IArrayCreationOperation || (o is IPropertyReferenceOperation p && !Simple(p)));
	// `Main.tile[x, y].active()` and its kind only read the tile.
	static bool PureCall(IInvocationOperation i) => i.TargetMethod.ContainingType.ToDisplayString() is "Terraria.Tile" && i.TargetMethod.Parameters.Length == 0 && !i.TargetMethod.ReturnsVoid || i.TargetMethod.ContainingType.ToDisplayString() == "System.Math";
	static bool Simple(IPropertyReferenceOperation p) => IsGenRand(p) || !(p.Property.DeclaringSyntaxReferences.Length > 0) || Translator.IsAuto(p.Property);

	static bool IsGenRand(IOperation op) => op is IPropertyReferenceOperation p && p.Property.ToDisplayString() is "Terraria.WorldGen.genRand" or "Terraria.WorldBuilding.GenBase._random" or "Terraria.GameContent.Biomes.CaveHouse.HouseBuilder._random" || op is IFieldReferenceOperation f && f.Field.ToDisplayString() == "Terraria.Main.rand";
	static bool IsMainTile(IOperation op) => op is IFieldReferenceOperation f && f.Field.ToDisplayString() == "Terraria.Main.tile" || op is IPropertyReferenceOperation p && p.Property.ToDisplayString() is "Terraria.WorldBuilding.GenBase._tiles" or "Terraria.GameContent.Biomes.CaveHouse.HouseBuilder._tiles";

	readonly Stack<string> _access = new Stack<string>();
	readonly Dictionary<ISymbol, IOperation> _alias = new Dictionary<ISymbol, IOperation>(SymbolEqualityComparer.Default);

	Place PlaceOf(IOperation op, bool pureUse = true)
	{
		switch (op)
		{
			case IFieldReferenceOperation hf when Facts.Play && Held(hf) && hf.Field.ContainingType.IsValueType: return new Place { Text = Expr(hf), Type = op.Type };
			case ILocalReferenceOperation or IParameterReferenceOperation when _shared.Contains(Variable(op)): return new Place { Text = Translator.Snake(Variable(op).Name), Var = true, Type = op.Type };
			case IEventReferenceOperation e when Translator.KeptEvent(e.Event): return Member(e.Event, e.Event.Type, e.Instance, op);
			case ILocalReferenceOperation l when _alias.TryGetValue(l.Local, out var same): return PlaceOf(same, pureUse);
			case ILocalReferenceOperation l: return new Place { Text = Translator.VarName(l.Local), Type = op.Type };
			case IParameterReferenceOperation p when p.Parameter.RefKind != RefKind.None && _t.Aliased(p.Parameter.ContainingSymbol as IMethodSymbol): return new Place { Text = Translator.VarName(p.Parameter), Var = true, Type = op.Type };
			case IParameterReferenceOperation p: return new Place { Text = p.Parameter.RefKind == RefKind.None ? Translator.VarName(p.Parameter) : "(*" + Translator.VarName(p.Parameter) + ")", Type = op.Type };
			case IInstanceReferenceOperation i when i.ReferenceKind == InstanceReferenceKind.ContainingTypeInstance: return new Place { Text = "this", Type = op.Type };
			case IFieldReferenceOperation f:
				if (IsMainTile(f)) throw No(op, "Main.tile without an index");
				return Member(f.Field, f.Field.Type, f.Instance, op);
			case IConditionalAccessInstanceOperation: return new Place { Text = _access.Peek(), Type = op.Type };
			case IPropertyReferenceOperation p when Translator.IsAuto(p.Property): return Member(p.Property, p.Property.Type, p.Instance, op);
			case IArrayElementReferenceOperation a when a.Indices.Length == 3:
				return new Place { Text = ArrayOf(a.ArrayReference, false) + ".at(" + string.Join(", ", a.Indices.Select(i => "(" + Expr(i) + ") as i32")) + ")", Var = true, Pure = false, Type = op.Type };
			case IArrayElementReferenceOperation a when a.Indices.Length == 2 && !IsMainTile(a.ArrayReference):
				bool pure2 = pureUse && a.Indices.All(Pure);
				return new Place { Text = ArrayOf(a.ArrayReference, pure2) + ".at((" + Expr(a.Indices[0]) + ") as i32, (" + Expr(a.Indices[1]) + ") as i32)", Var = true, Pure = false, Type = op.Type };
			case IArrayElementReferenceOperation a when a.Indices.Length == 1 && !IsMainTile(a.ArrayReference):
				bool pure = pureUse && Pure(a.Indices[0]);
				if ((a.Indices[0] is IConversionOperation hc ? hc.Operand : a.Indices[0]) is IUnaryOperation { OperatorKind: UnaryOperatorKind.Hat } hat)
				{
					if (!Pure(a.ArrayReference)) throw No(a, "an index from the end");
					string whole = ArrayOf(a.ArrayReference, true);
					return new Place { Text = whole + ".at((" + whole + ".len() - (" + Expr(hat.Operand) + ")) as usize)", Var = true, Pure = false, Type = op.Type };
				}
				return new Place { Text = ArrayOf(a.ArrayReference, pure) + ".at((" + Expr(a.Indices[0]) + ") as usize)", Var = true, Pure = false, Type = op.Type };
		}
		return null;
	}

	Place Member(ISymbol f, ITypeSymbol type, IOperation inst, IOperation op)
	{
		if (Facts.IsText(f.ContainingType)) throw No(op, "a part of a text");
		// The one thing the window holds that the game asks: how much bait lies in the water.
		// What vanilla's window object holds of the game.
		if (Facts.Play && !f.IsStatic && f.ContainingType.ToDisplayString() == "Terraria.Main" && f.Name is "shop" or "_achievements" or "DiscoStyle") return new Place { Text = "g." + (f.Name == "DiscoStyle" ? "disco_style" : f.Name.Trim('_')), Var = true, Type = type };
		if (Facts.Play && f.IsStatic && f.Name == "instance" && f.ContainingType.ToDisplayString() == "Terraria.Main") return new Place { Text = "Cut", Pure = true, Type = type };
		if (f.Name == "SpelunkerProjectileHelper" && Facts.Play) return new Place { Text = "g.spelunker", Var = true, Type = type };
		if (f.Name == "ChumBucketProjectileHelper" && Facts.Play) return new Place { Text = "g.chum", Var = true, Type = type };
		if (f.IsStatic) return new Place { Text = _t.StaticField(f, type, op.Syntax), Var = true, Type = type };
		string n = _t.InstanceField(f, type, op.Syntax);
		if (Translator.AnyEntity(inst?.Type)) n += "()";
		if (!f.ContainingType.IsValueType) return new Place { Text = Receiver(inst) + "." + n, Var = true, Pure = Pure(inst), Type = type };
		var p = PlaceOf(inst);
		if (p == null) return new Place { Text = Expr(inst) + "." + n, Type = type };
		if (p.Var) return new Place { Text = p.Text, Var = true, Field = (p.Field ?? "") + "." + n, Pure = p.Pure, Type = type };
		return new Place { Text = p.Text + "." + n, Type = type };
	}

	/// A `&Arr` (or something that acts like one) for indexing. `pure`: nothing in the statement can write the variable that holds the array.
	string ArrayOf(IOperation a, bool pure)
	{
		var p = PlaceOf(a, pure);
		if (p == null) return Expr(a);
		if (p.Field != null) return Expr(a);
		if (!p.Var) return p.Text;
		return pure ? "unsafe { " + p.Text + ".r() }" : p.Text + ".get()";
	}

	/// The same for a list, which can also be the base of a class.
	string ListOf(IOperation a, bool pure) => a is IInstanceReferenceOperation && IsListType(a.Type) ? "this.base_.get()" : Translator.ListBase(a.Type) != null && !Translator.JustList(a.Type) ? Receiver(a) + ".base_.get()" : ArrayOf(a, pure);

	/// The object whose member is used: no copy for locals.
	string Receiver(IOperation op)
	{
		var p = PlaceOf(op);
		return p != null && !p.Var ? p.Text : Expr(op);
	}

	string Load(Place p) => p.Var ? p.Text + ".get()" + (p.Field ?? "") : p.Text + (CopyType(p.Type) ? "" : ".clone()");
	static bool CopyType(ITypeSymbol t) => Translator.IsCopy(t);

	string Store(Place p, string v)
	{
		if (!p.Var) return p.Text + " = " + v + ";\n";
		if (p.Field == null) return p.Text + ".set(" + v + ");\n";
		return "{\n" + Hold("v_", p.Text) + "let w_ = " + v + ";\nlet mut t_ = v_.get();\nt_" + p.Field + " = w_;\nv_.set(t_);\n}\n";
	}

	/// A field of an object that holds a tile.
	static bool Held(IOperation op) => op is IFieldReferenceOperation { Field: { IsStatic: false } f } && Translator.IsSourceTile(f.Type) && (f.ContainingType.TypeKind == TypeKind.Class || Facts.Play);

	string Assign(ISimpleAssignmentOperation a, bool value)
	{
		if (!value && Held(a.Target)) { var hf = (IFieldReferenceOperation)a.Target; if (hf.Field.ContainingType.IsValueType) return PlaceOf(hf.Instance).Text + "." + _t.InstanceField(hf.Field, hf.Type, hf.Syntax) + " = HeldTile::new(" + Expr(a.Value) + ");\n"; return Receiver(hf.Instance) + "." + _t.InstanceField(hf.Field, hf.Type, hf.Syntax) + ".set(HeldTile::new(" + Expr(a.Value) + "));\n"; }
		if (a.IsRef) throw No(a, "a ref assignment");
		if (!value && TouchesScratch(a.Target)) return ScratchEffects(a.Target) + Effects(new[] { a.Value });
		if (Facts.Play && a.Target is IFieldReferenceOperation { Field: { Name: "ChatText" } } && Bare(a.Value) is IInvocationOperation { TargetMethod: { Name: "GetText" } } tk) return PlaceOf(a.Target).Text + ".set(" + Expr(tk.Arguments[0].Value) + ")";
		// `Main.npc[i].homeTileX = x`: someone who lives in the new world (given.rs).
		if (!Facts.Play && !value && a.Target is IMemberReferenceOperation { Instance: IArrayElementReferenceOperation { Indices: { Length: 1 } } pe } pm && pe.ArrayReference is IFieldReferenceOperation { Field: var pf } && pf.ToDisplayString() == "Terraria.Main.npc" && pm.Member.Name is "homeless" or "homeTileX" or "homeTileY" or "GivenName" or "townNpcVariationIndex" or "direction")
			// Which way they look is not kept in a world file. A name stays the key of its text: the language is not the generator's business.
			if (pm.Member.Name == "direction") return Pure(pe.Indices[0]) && Pure(a.Value) ? "" : throw No(a, "a direction with effects"); else
			return "crate::given::townsperson(g, " + Expr(pe.Indices[0]) + ")." + Translator.Snake(pm.Member.Name) + ".set(" + (a.Value is IInvocationOperation { TargetMethod: { Name: "GetTextValue" }, Arguments: { Length: 1 } } gt && gt.Arguments[0].Value.ConstantValue.Value is string gk ? "Str::new(" + SymbolDisplay.FormatLiteral(gk, true) + ")" : Expr(a.Value)) + ");\n";
		// The text on the loading screen is made by the caller of the generator.
		if (!value && a.Target is IFieldReferenceOperation tx && tx.Field.ToDisplayString() == "Terraria.Main.statusText") return a.Value.DescendantsAndSelf().Any(o => o is IInvocationOperation or IAssignmentOperation or IIncrementOrDecrementOperation) ? throw No(a, "a status text with effects") : "";
		// The record of the finished passes belongs to the runner.
		if (!value && a.Target is IMemberReferenceOperation wm && wm.Member.ContainingType.ToDisplayString() == "Terraria.WorldBuilding.WorldManifest") return "";
		if (!value && a.Target is IMemberReferenceOperation wt && Facts.Write.TryGetValue(wt.Member.ToDisplayString(), out string given)) return given + ".set(" + Expr(a.Value) + ");\n";
		if (!value && a.Target is IFieldReferenceOperation mr && mr.Field.ToDisplayString() == "Terraria.Main.rand") return a.Value is IObjectCreationOperation { Arguments: { Length: 1 } sa } ? "g.rand.reseed(" + Expr(sa[0].Value) + ");\n" : throw No(a, "a new random stream");
		if (Facts.Play && !value && a.Target is IFieldReferenceOperation { Field: { Name: "Manifest" } mt } && mt.ContainingType.ToDisplayString() == "Terraria.WorldGen")
			return "g.set_manifest(" + (Bare(a.Value) is IInvocationOperation { TargetMethod: { Name: "Deserialize" } } md ? Expr(md.Arguments[0].Value) : a.Value is IObjectCreationOperation { Arguments: { Length: 0 }, Initializer: null } ? "Str::new(\"\")" : throw No(a, "a manifest from elsewhere")) + ");\n";
		// A field the state leaves out: whatever reads it is a stop, so writing it does nothing.
		if (Facts.Play && !value && a.Target is IFieldReferenceOperation { Field: var lf, Instance: null or IInstanceReferenceOperation } && _t.Left.ContainsKey(Translator.CsName(lf.ContainingType) + "." + lf.Name)) return Outside(a.Value);
		if (Facts.Play && !value && Facts.IsCut(a.Target.Type) && !TouchesCut(a.Target)) return Effects((a.Target is IMemberReferenceOperation { Instance: { } tm } ? new[] { tm } : Array.Empty<IOperation>()).Append(a.Value));
		if (Facts.Play && !value && a.Target is IFieldReferenceOperation { Field: { Name: "waterLine" or "lavaLine" } gw } && gw.ContainingType.ToDisplayString() == "Terraria.WorldBuilding.GenVars") return "g." + Translator.Snake(gw.Name) + ".set(" + Expr(a.Value) + ");\n";
		// Where the generator put the shimmer: only the generator reads it, and it has a state of its own.
		if (Facts.Play && !value && a.Target is IFieldReferenceOperation { Field: { Name: "shimmerPosition" } } && Pure(a.Value)) return "";
		if (Facts.Play && !value && (TouchesCut(a.Target) && Rootless(a.Target) || Window(a.Target) || a.Target is IFieldReferenceOperation { Field: { Name: "Name" } nf } && nf.ContainingType.Name == "CustomDefinition")) return Effects(new[] { a.Value });
		if (TouchesCut(a.Target)) return value ? Cut(a, a.Target.Syntax.ToString()) : Cut0(a, Name(a.Target));
		if (Facts.IsInert(a.Target.Type)) return "";
		if (a.Target is IPropertyReferenceOperation p && !Translator.IsAuto(p.Property))
		{
			if (!value) return SetProperty(p, a);
			string v = Expr(a.Value); _held[a.Value] = "v_.clone()";
			try { return "{\nlet v_ = " + v + ";\n" + SetProperty(p, a) + "v_\n}"; } finally { _held.Remove(a.Value); }
		}
		if (a.Target is IArrayElementReferenceOperation e && IsMainTile(e.ArrayReference))
		{
			// The grid is as large as the world: what vanilla empties beyond a smaller world's edge is not there.
			if (Facts.Play && !value && IsNull(a.Value)) return "";
			// Vanilla does this only where the world has no tile object yet; the native grid always has one, so the values are copied.
			if (Facts.Play && Bare(a.Value) is IObjectCreationOperation { Arguments: { Length: 0 } }) return "g.grid.make(" + Expr(e.Indices[0]) + ", " + Expr(e.Indices[1]) + ")" + (value ? "" : ";\n");
			if (value) throw No(a, "a tile reference stored in the world");
			return (Facts.Play ? "g.grid.make(" : "g.grid.at(") + Expr(e.Indices[0]) + ", " + Expr(e.Indices[1]) + ").set_data(" + Expr(a.Value) + ".data());\n";
		}
		if (a.Target is IFieldReferenceOperation fx && Facts.Fixed.ContainsKey(fx.Field.ToDisplayString())) throw No(a, "a write to a flag the translator takes as fixed");
		if (!value && a.Target is IInstanceReferenceOperation && CopyType(a.Target.Type) && a.Target.Type.IsValueType) return (_m?.MethodKind == MethodKind.Constructor ? "this = " : "*this = ") + Expr(a.Value) + ";\n";
		if (a.Target is IDiscardOperation) return "let _ = " + Expr(a.Value) + ";\n";
		var t = PlaceOf(a.Target, Pure(a.Value)) ?? throw No(a.Target, "an assignment to this");
		if (!value) return Store(t, Expr(a.Value)) + Overlay(a.Target);
		return "{\nlet x_ = " + Expr(a.Value) + ";\n" + Store(t, CopyType(t.Type) ? "x_" : "x_.clone()") + "x_\n}";
	}

	/// Two fields of a struct in the same place (ProjectileKey, FloatIntUnion): writing one is writing the other.
	string Overlay(IOperation target, string into = null)
	{
		if (!Facts.Play || target is not IFieldReferenceOperation { Field: { IsStatic: false } f } fr || !f.ContainingType.IsValueType) return "";
		static object At(IFieldSymbol x) => x.GetAttributes().FirstOrDefault(a => a.AttributeClass?.Name == "FieldOffsetAttribute")?.ConstructorArguments[0].Value;
		if (At(f) is not { } at) return "";
		string s = "", from = Translator_Prim(f.Type), my = into ?? PlaceOf(fr.Instance).Text + ".";
		foreach (var o in f.ContainingType.GetMembers().OfType<IFieldSymbol>().Where(o => !o.IsStatic && !SymbolEqualityComparer.Default.Equals(o, f) && at.Equals(At(o))))
		{
			string to = Translator_Prim(o.Type), v = my + _t.InstanceField(f, f.Type, fr.Syntax);
			if (!(from is "u32" or "i32" or "f32" && to is "u32" or "i32" or "f32")) throw No(target, "fields in one place of types " + from + " and " + to);
			s += my + _t.InstanceField(o, o.Type, fr.Syntax) + " = " + (from == "f32" ? v + ".to_bits() as " + to : to == "f32" ? "f32::from_bits(" + v + " as u32)" : v + " as " + to) + ";\n";
		}
		return s;
	}

	static string Name(IOperation op) => (op is IMemberReferenceOperation m ? m.Member.ToDisplayString() : op.Syntax.ToString()).Replace("Terraria.", "").Replace("\"", "'");

	string SetProperty(IPropertyReferenceOperation p, ISimpleAssignmentOperation a)
	{
		// The room a list has beside its elements.
		if (Facts.Play && p.Property.Name == "Capacity" && IsListType(p.Property.ContainingType) && Pure(a.Value)) return "";
		string full = p.Property.ToDisplayString();
		if (p.Property.Name == "Position" && Facts.IsStream(p.Property.ContainingType)) return Receiver(p.Instance) + ".set_position(" + Expr(a.Value) + ");\n";
		if (full == "Terraria.WorldBuilding.GenerationProgress.Message") return "g.progress.text(\"" + TextKey(a.Value) + "\");\n";
		if (full == "Terraria.WorldBuilding.GenerationProgress.Value") return "g.progress.set_f64(" + Expr(a.Value) + ");\n";
		if (IsListType(p.Property.ContainingType) && p.Property.IsIndexer) return ListOf(p.Instance, false) + ".set(" + Expr(p.Arguments[0].Value) + ", " + Expr(a.Value) + ");\n";
		if (Kind(p.Property.ContainingType) == "Map" && p.Property.IsIndexer) return ArrayOf(p.Instance, false) + ".set(" + Expr(p.Arguments[0].Value) + ", " + Expr(a.Value) + ");\n";
		// `color.R = 5`: the value is changed where it stands.
		if (Facts.Play && p.Property.DeclaringSyntaxReferences.Length == 0 && p.Instance != null && Extern(p.Property.ContainingType) != null && PlaceOf(p.Instance) is Place { Pure: true } sp)
			return "{\nlet mut t_ = " + Load(sp) + ";\nt_.set_" + Translator.Snake(p.Property.Name).TrimEnd('_') + "(" + Expr(a.Value) + ");\n" + Store(sp, "t_") + "}\n";
		if (p.Property.DeclaringSyntaxReferences.Length == 0 || p.Property.SetMethod == null) throw No(p, "setting " + full);
		if (p.Property.IsIndexer) return Call(p.Property.SetMethod, p.Instance, p.Arguments.Select(x => ((IParameterSymbol)p.Property.SetMethod.Parameters[x.Parameter.Ordinal], Expr(x.Value), Pure(x.Value))).Append((p.Property.SetMethod.Parameters.Last(), Expr(a.Value), Pure(a.Value))).ToList(), a) + ";\n";
		return Call(p.Property.SetMethod, p.Instance, new List<(IParameterSymbol, string, bool)> { (p.Property.SetMethod.Parameters[0], Expr(a.Value), Pure(a.Value)) }, a) + ";\n";
	}

	/// The localisation key of a progress text.
	string TextKey(IOperation v)
	{
		if (v is IPropertyReferenceOperation p && p.Property.ToDisplayString() == "Terraria.Localization.LocalizedText.Value" && p.Instance is IArrayElementReferenceOperation e
			&& e.ArrayReference is IFieldReferenceOperation f && f.Field.ToDisplayString() == "Terraria.Lang.gen" && e.Indices[0].ConstantValue.HasValue) return "LegacyWorldGen." + e.Indices[0].ConstantValue.Value;
		if (v is IInvocationOperation i && i.TargetMethod.ContainingType.ToDisplayString() == "Terraria.Localization.Language" && i.TargetMethod.Name == "GetTextValue" && i.Arguments.Skip(1).All(x => Pure(x.Value)) && i.Arguments[0].Value.ConstantValue.HasValue) return (string)i.Arguments[0].Value.ConstantValue.Value;
		// A text with a percentage behind it: the percentage is the pass's progress value.
		if (v is IBinaryOperation b && b.OperatorKind == BinaryOperatorKind.Add) return TextKey(b.LeftOperand);
		if (v is IConversionOperation c) return TextKey(c.Operand);
		throw No(v, "a progress text");
	}

	/// `x.P = f(x.P)`, with x computed once.
	string Step(IPropertyReferenceOperation pr, Func<string, string> next, IOperation at)
	{
		string set() => Call(pr.Property.SetMethod, pr.Instance, new List<(IParameterSymbol, string, bool)> { (pr.Property.SetMethod.Parameters[0], next(Property(pr)), false) }, at) + ";\n";
		if (pr.Instance == null || Pure(pr.Instance)) return set();
		if (pr.Instance.Type.IsValueType) throw No(at, "a compound assignment to a property");
		string n = "i" + ++_n + "_", pre = "let " + n + " = " + Expr(pr.Instance) + ";\n";
		_held[pr.Instance] = n + ".clone()";
		try { return "{\n" + pre + set() + "}\n"; } finally { _held.Remove(pr.Instance); }
	}
	string Compound(ICompoundAssignmentOperation a, bool value)
	{
		if (!value && TouchesScratch(a.Target)) return ScratchEffects(a.Target) + Effects(new[] { a.Value });
		if (TouchesCut(a.Target)) return value ? Cut(a, Name(a.Target)) : Cut0(a, Name(a.Target));
		if (Facts.Play && !value && a.OperatorMethod == null && a.Target is IPropertyReferenceOperation { Property.IsIndexer: true } mp && Kind(mp.Property.ContainingType) == "Map")
		{
			string mt = Translator_Prim(mp.Type) ?? throw No(a), mm = Translator_Prim(a.Value.Type) ?? throw No(a);
			return "{\nlet m_ = " + ArrayOf(mp.Instance, false) + ".clone();\nlet k_ = " + Expr(mp.Arguments[0].Value) + ";\nm_.set(k_, " + Cast(Binary(a.OperatorKind, Cast("m_.get(&k_)", mt, mm, a), Expr(a.Value), mm, a), mm, mt, a) + ");\n}\n";
		}
		if (!value && a.Target is IPropertyReferenceOperation { Property: { Name: "Position" } } sp && Facts.IsStream(sp.Property.ContainingType) && a.OperatorKind == BinaryOperatorKind.Add && Pure(sp.Instance)) return Receiver(sp.Instance) + ".set_position(" + Receiver(sp.Instance) + ".position() + " + Expr(a.Value) + ");\n";
		if (a.Target is IPropertyReferenceOperation pr && !Translator.IsAuto(pr.Property))
		{
			if (value || pr.Property.SetMethod == null || pr.Property.IsIndexer) throw No(a, "a compound assignment to a property");
			return Step(pr, now =>
			{
				if (a.OperatorMethod != null) return Call(a.OperatorMethod, null, new List<(IParameterSymbol, string, bool)> { (a.OperatorMethod.Parameters[0], now, false), (a.OperatorMethod.Parameters[1], Expr(a.Value), Pure(a.Value)) }, a);
				string pt = Translator_Prim(pr.Type) ?? throw No(a), pm = Translator_Prim(a.Value.Type) ?? throw No(a);
				return Cast(Binary(a.OperatorKind, Cast(now, pt, pm, a), Expr(a.Value), pm, a), pm, pt, a);
			}, a);
		}
		var t = PlaceOf(a.Target, Pure(a.Value));
		if (t == null) throw No(a.Target, "a compound assignment to this");
		string calc(string left)
		{
			if (a.OperatorMethod != null) return Call(a.OperatorMethod, null, new List<(IParameterSymbol, string, bool)> { (a.OperatorMethod.Parameters[0], left, true), (a.OperatorMethod.Parameters[1], Expr(a.Value), Pure(a.Value)) }, a);
			bool shift = a.OperatorKind == BinaryOperatorKind.LeftShift || a.OperatorKind == BinaryOperatorKind.RightShift;
			string target = Translator_Prim(t.Type) ?? throw No(a);
			string mid = shift ? (target is "i64" or "u64" or "u32" ? target : "i32") : Translator_Prim(a.Value.Type) ?? throw No(a);
			return Cast(Binary(a.OperatorKind, Cast(left, target, mid, a), Expr(a.Value), mid, a), mid, target, a);
		}
		if (!t.Var) return value ? "{\n" + t.Text + " = " + calc(t.Text) + ";\n" + (Overlay(a.Target) == "" ? t.Text : throw No(a, "a union changed inside an expression")) + "\n}" : t.Text + " = " + calc(t.Text) + ";\n" + Overlay(a.Target);
		if (t.Pure && t.Field == null && !value) return t.Text + ".set(" + calc(t.Text + ".get()") + ");\n";
		string s = "{\n" + Hold("v_", t.Text) + "let n_ = " + calc("v_.get()" + (t.Field ?? "")) + ";\n" + (t.Field == null ? "v_.set(n_);\n" : "let mut t_ = v_.get();\nt_" + t.Field + " = n_;\nv_.set(t_);\n");
		return s + (value ? "n_\n}" : "}\n");
	}

	string ListOrMap(IPropertyReferenceOperation p) => Kind(p.Property.ContainingType) == "Map" ? ArrayOf(p.Instance, false) : ListOf(p.Instance, false);
	string Increment(IIncrementOrDecrementOperation a, bool value)
	{
		if (a.OperatorMethod != null || a.IsLifted) throw No(a);
		if (!value && TouchesScratch(a.Target)) return ScratchEffects(a.Target);
		if (TouchesCut(a.Target)) return value ? Cut(a, Name(a.Target)) : Cut0(a, Name(a.Target));
		if (!value && a.Target is IPropertyReferenceOperation { Property.IsIndexer: true } mp && (Kind(mp.Property.ContainingType) == "Map" || Facts.Play && Kind(mp.Property.ContainingType) == "List"))
			return "{\nlet m_ = " + ListOrMap(mp) + ".clone();\nlet k_ = " + Expr(mp.Arguments[0].Value) + ";\nm_.set(k_, m_.get(" + (Kind(mp.Property.ContainingType) == "Map" ? "&" : "") + "k_) " + (a.Kind == OperationKind.Increment ? "+" : "-") + " 1);\n}\n";
		if (a.Target is IPropertyReferenceOperation pr && !Translator.IsAuto(pr.Property))
		{
			if (value || pr.Property.SetMethod == null || pr.Property.IsIndexer) throw No(a, "an increment of a property");
			string pt = Translator_Prim(pr.Type) ?? throw No(a);
			return Step(pr, now => "(" + now + (a.Kind == OperationKind.Increment ? " + " : " - ") + (pt[0] == 'f' ? "1.0" : "1") + ")", a);
		}
		var t = PlaceOf(a.Target) ?? throw No(a.Target, "an increment of this");
		string ty = Translator_Prim(t.Type) ?? throw No(a), one = ty[0] == 'f' ? "1.0" : "1", sign = a.Kind == OperationKind.Increment ? "+" : "-";
		if (!value) return !t.Var ? $"{t.Text} {sign}= {one};\n" : t.Pure && t.Field == null ? $"{t.Text}.set({t.Text}.get() {sign} {one});\n"
			: "{\n" + Hold("v_", t.Text) + $"let mut t_ = v_.get();\nt_{t.Field} {sign}= {one};\nv_.set(t_);\n}}\n";
		string keep = a.IsPostfix ? "o_" : "o_ " + sign + " " + one;
		if (!t.Var) return $"{{\nlet o_ = {t.Text};\n{t.Text} = o_ {sign} {one};\n{keep}\n}}";
		return "{\n" + Hold("v_", t.Text) + $"let mut t_ = v_.get();\nlet o_ = t_{t.Field};\nt_{t.Field} = o_ {sign} {one};\nv_.set(t_);\n{keep}\n}}";
	}

	// ---- expressions ----

	string Literal(object v, ITypeSymbol type, IOperation op)
	{
		if (v == null) return "Default::default()";
		if (v is string s) return "Str::new(" + SymbolDisplay.FormatLiteral(s, true) + ")";
		if (type != null && type.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T) throw No(op, "a nullable constant");
		string ty = type == null ? null : Translator_Prim(type);
		if (v is bool b) return b ? "true" : "false";
		if (v is char c) return ((int)c) + "u16";
		if (v is double d) return Neg(Translator.F64(d) + (Translator.F64(d).Contains("f64") ? "" : "f64"));
		if (v is float f)
		{
			if (float.IsNaN(f) || float.IsInfinity(f)) return float.IsNaN(f) ? "f32::NAN" : f > 0 ? "f32::INFINITY" : "f32::NEG_INFINITY";
			string t = f.ToString("R", CultureInfo.InvariantCulture).Replace("E+", "e").Replace("E", "e");
			return Neg(t + (t.Contains('.') || t.Contains('e') ? "" : ".0") + "f32");
		}
		return Neg(Convert.ToString(v, CultureInfo.InvariantCulture) + (ty ?? throw No(op, "a constant")));
	}
	static string Neg(string s) => s.StartsWith("-") ? "(" + s + ")" : s;

	/// Operations whose value stands in a variable already.
	readonly Dictionary<IOperation, string> _held = new Dictionary<IOperation, string>();
	string Expr(IOperation op)
	{
		if (_held.TryGetValue(op, out string held)) return held;
		if (op.ConstantValue.HasValue && op.Type != null && !(op is IConversionOperation cv && cv.Type.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T)) return Literal(op.ConstantValue.Value, op.Type, op);
		if (IsGenRand(op)) return "g.rand.clone()";
		if (op.Type?.SpecialType == SpecialType.System_Boolean && Known(op) is bool kb) return kb ? "true" : "false";
		if (op is IFieldReferenceOperation ff && Facts.Fixed.TryGetValue(ff.Field.ToDisplayString(), out var fv)) return Literal(fv, op.Type, op);
		if (Facts.Play && op is IPropertyReferenceOperation { Property: { Name: "Value" }, Instance: IInvocationOperation { TargetMethod: { Name: "RandomFromCategory" }, Arguments: { Length: 2 } ra } } && IsGenRand(ra[1].Value)) return "crate::given::random_text(g, &" + Expr(ra[0].Value) + ")";
		if (op is IPropertyReferenceOperation { Property: { Name: "Value" }, Instance: IInvocationOperation { TargetMethod: { Name: "RandomFromCategory" } } rc } && rc.Arguments[1].Value.Syntax.ToString() == "genRand")
			return "crate::given::random_text(g, \"" + rc.Arguments[0].Value.ConstantValue.Value + "\")";
		// The special seeds the player chose, by the name of their class.
		if (op is IPropertyReferenceOperation { Property: { Name: "Enabled" }, Instance: IInvocationOperation { TargetMethod: { Name: "Get" } og } } && og.ContainingType.Name == "WorldGenerationOptions") return "g.special." + Translator.Snake(og.TypeArguments[0].Name.Replace("WorldSeedOption_", "")) + ".get()";
		if (op is IMemberReferenceOperation rd && Facts.Read.TryGetValue(rd.Member.ToDisplayString(), out string given)) return given;
		if (op is IArrayElementReferenceOperation && Facts.Scratch(op.Type)) { string e = ScratchEffects(op); return e == "" ? "Cut" : "{\n" + e + "Cut\n}"; }
		if (_idle && TouchesScratch(op) && Translator_Prim(op.Type) is string idle) return idle + "::default()";
		// The colour of dust that is not made.
		if (!Facts.Play && op is IObjectCreationOperation { Arguments: var ca } && op.Type.ToDisplayString() == "Microsoft.Xna.Framework.Color" && ca.All(x => Pure(x.Value))) return "Cut";
		if (Facts.IsInert(op.Type) && !(op is ILocalReferenceOperation or IParameterReferenceOperation)) return Pure(op) || op is IObjectCreationOperation || op is IInvocationOperation || op is IConversionOperation ? "Cut" : throw No(op, "a source with effects");
		if (op is IInvocationOperation inv && Special(inv) is string sp) return sp;
		if (Facts.Play && op is IInvocationOperation sv && StartSpecial(sv) is string ss) return ss;
		// The number of a kind of tile entity: one field for each T in C#.
		if (Facts.Play && op is IFieldReferenceOperation { Field: { Name: "EntityTypeID", ContainingType: { Name: "TileEntityType", TypeArguments: { Length: 1 } ek } } } && ek[0] is INamedTypeSymbol { IsAbstract: false } kind) return "(crate::given::entity_id::" + _t.Module(kind).ToUpperInvariant() + " as u8)";
		if (Facts.Play && op is IFieldReferenceOperation { Field: { IsStatic: true } hf })
			switch (hf.ToDisplayString())
			{
				// What the program is started with: the folder of the saves, the port (15b-10). `Program.IsXna` is false in the Linux version.
				case "Terraria.Lang.chestType": case "Terraria.Lang.chestType2": case "Terraria.Lang.dresserType": return "crate::given::lang_table(g, \"" + hf.Name + "\")";
				case "Terraria.Program.SavePath": return "g.save_path()";
				case "Terraria.Program.IsXna": return "false";
				case "ReLogic.Utilities.SlotId.Invalid": return "SlotId::INVALID";
				case "System.IO.Path.DirectorySeparatorChar": return Literal('/', op.Type, op);
				case "System.TimeSpan.Zero": return "TimeSpan::default()";
			}
		if (Facts.Play && op is IMemberReferenceOperation { Member: var wmm })
			switch (wmm.ToDisplayString())
			{
				case "Terraria.GameContent.UI.NewCraftingUI.Visible" or "Terraria.Graphics.Capture.CaptureManager.Active" or "Terraria.GameContent.TextureAssets.IsLoaded" or "ReLogic.Content.Asset<Microsoft.Xna.Framework.Graphics.Texture2D>.IsLoaded" or "System.Diagnostics.Stopwatch.IsRunning": return "false";
				case "Terraria.UI.ItemSlot.CircularRadialOpacity" or "Terraria.UI.ItemSlot.QuicksRadialOpacity": return "0.0f32";
				case "Terraria.Testing.DebugOptions.FakeNetOffset": return "Vector2::default()";
				case "Terraria.Graphics.Camera.SmallerScaledAxis": return "crate::given::smaller_axis(g)";
				case "Terraria.Localization.GameCulture.IsActive": return "true";
				case "Terraria.UI.Gamepad.UILinkPointNavigator.InUse": return "false";
				case "Terraria.UI.Gamepad.UILinkPointNavigator.CurrentPage": return "0i32";
				case "Microsoft.Xna.Framework.Matrix.Identity": return "Turn(0.0)";
				case "Terraria.Graphics.Capture.CaptureManager.IsCapturing": return "false";
				case "Terraria.Main.BlackFadeDist": return "crate::given::black_fade(g)";
				case "Terraria.Graphics.Camera.UnscaledSize" or "Terraria.Graphics.Camera.ScaledSize": return "crate::given::screen_size(g)";
				case "Terraria.Graphics.Camera.UnscaledPosition" or "Terraria.Graphics.Camera.ScaledPosition": return "g.main.screen_position.get()";
				case "Microsoft.Xna.Framework.Vector2.X" when op.Syntax.ToString() == "Main.GameViewMatrix.RenderZoom.X": return "1.0f32";
				case "Terraria.ID.Colors.CurrentLiquidColor": return "Color::default()";
				case "Terraria.GameContent.Skies.CreditsRollSky.AmountOfTimeNeededForFullPlay": return "crate::given::CREDITS_TIME";
				case "Terraria.Graphics.FinalFractalHelper.FinalFractalProfile.trailWidth": return Expr(Instance(op)) + ".width";
				case "Terraria.Graphics.FinalFractalHelper.FinalFractalProfile.trailColor": return Expr(Instance(op)) + ".color";
				case "System.TimeSpan.TotalSeconds" when op.Syntax.ToString() == "Main.gameTimeCache.TotalGameTime.TotalSeconds": return "crate::given::game_seconds(g)";
				case "Microsoft.Xna.Framework.Color.PackedValue": return "(" + Expr(Instance(op)) + ").packed()";
				case var cc when cc.StartsWith("Terraria.CombatText.") && op.Type.Name == "Color": return "crate::effects::color(\"" + wmm.Name + "\")";
			}
		if (Facts.Play && Files(op) is string file) return file;
		// A sound or another thing the state does not hold: it is passed on, and has no contents.
		if (Facts.Play && op is IMemberReferenceOperation or IArrayElementReferenceOperation && Facts.IsCut(op.Type) && (Instance(op) == null || Pure(Instance(op)))) return "Cut";
		if (Facts.Play && op is IObjectCreationOperation so && (Facts.IsSource(so.Type) || Facts.IsCut(so.Type))) return Create(so);
		if (Facts.Play && Words(op) is string words) return words;
		if (Facts.Play && op is IMemberReferenceOperation { Member: { Name: "Key" }, Instance: IInvocationOperation { TargetMethod: { Name: "GetNPCName" } } nn }) return "crate::given::npc_name_key(g, " + Expr(nn.Arguments[0].Value) + ", " + _t.NameOf(_t.NpcIds, op.Syntax) + ", " + _t.Method(_t.NpcIds.GetMembers("FromNetId").OfType<IMethodSymbol>().Single(), op.Syntax) + ")";
		if (!(op is ILocalReferenceOperation or IParameterReferenceOperation or IConversionOperation or IDefaultValueOperation or ILiteralOperation or IParenthesizedOperation or IConditionalAccessInstanceOperation or IConditionalOperation or ICoalesceOperation)
			&& (Facts.IsCut(op.Type) || TouchesCut(op) || (op is IInvocationOperation ci && Facts.IsCutMember(ci.TargetMethod)))) return Cut(op, op is IInvocationOperation ni ? ni.TargetMethod.ToDisplayString() : op is IObjectCreationOperation ? "new " + op.Type.ToDisplayString() : Name(op));
		switch (op)
		{
			case ISwitchExpressionOperation s: return SwitchValue(s);
			case IEventReferenceOperation e when Translator.KeptEvent(e.Event): return Load(PlaceOf(e));
			case IIsPatternOperation i: return IsPattern(i);
			case IIsTypeOperation it when (Translator.AnyEntity(it.ValueOperand.Type) || Facts.IsAny(it.ValueOperand.Type)) && Translator.EntityKind(it.TypeOperand) is string ik: return "(" + (it.IsNegated ? "" : "!") + Expr(it.ValueOperand) + ".as_" + ik + "().is_null())";
			case IIsTypeOperation it when Facts.IsAny(it.ValueOperand.Type): return (it.IsNegated ? "!" : "") + Expr(it.ValueOperand) + ".is::<" + _t.Type(it.TypeOperand, it.Syntax) + ">()";
			case IIsTypeOperation it when it.TypeOperand is INamedTypeSymbol ic && it.ValueOperand.Type is INamedTypeSymbol iv && Translator.Is(ic, iv): return (it.IsNegated ? "!" : "") + _t.Test(ic) + "(&" + Receiver(it.ValueOperand) + ")";
			case IPropertyReferenceOperation { Property: { Name: "Ticks" }, Instance: IPropertyReferenceOperation { Property: { Name: "Now" } nw } } when Facts.Play && nw.ContainingType.ToDisplayString() == "System.DateTime": return "crate::given::clock_ticks()";
			case IPropertyReferenceOperation { Property: { Name: "Key" or "Value" } } kp when Translator.IsKeyValue(kp.Property.ContainingType): return Expr(kp.Instance) + "." + Translator.Snake(kp.Property.Name) + ".clone()";
			case IFieldReferenceOperation { Field: { Name: "Empty", ContainingType: { SpecialType: SpecialType.System_String } } } when Facts.Play: return "Str::new(\"\")";
			case IFieldReferenceOperation { Instance: { } hi } ht when Held(ht): return Receiver(hi) + "." + _t.InstanceField(ht.Field, ht.Type, ht.Syntax) + (ht.Field.ContainingType.IsValueType ? "" : ".get()") + ".tile(g)";
			case IPropertyReferenceOperation { Property: { Name: "Item1" or "Item2" or "Item3" } } tp when Translator.IsPair(tp.Property.ContainingType) || Translator.IsTriple(tp.Property.ContainingType): return Receiver(tp.Instance) + "." + Translator.Snake(tp.Property.Name) + ".get()";
			case IPropertyReferenceOperation { Property: { Name: "Current" } } ep when Translator.IsEnumerator(ep.Property.ContainingType): return Receiver(ep.Instance) + ".current()";
			case ICoalesceOperation c: return Coalesce(c);
			case IConditionalAccessOperation c: return Access(c);
			case IDelegateCreationOperation d: return Delegate(d);
			case ITranslatedQueryOperation q: return Expr(q.Operation);
			case IConditionalAccessInstanceOperation: return Load(PlaceOf(op));
			case IParenthesizedOperation p: return Expr(p.Operand);
			case IDefaultValueOperation: return "Default::default()";
			case IInterpolatedStringOperation si when Facts.Play: return "crate::given::join(&[" + string.Join(", ", si.Parts.Select(x => x is IInterpolatedStringTextOperation tx ? "&Str::new(" + SymbolDisplay.FormatLiteral((string)tx.Text.ConstantValue.Value, true) + ")" : "&" + Word(((IInterpolationOperation)x).Expression))) + "])";
			case ILiteralOperation l when !l.ConstantValue.HasValue || l.ConstantValue.Value == null: return "Default::default()";
			case IInstanceReferenceOperation i: return CopyType(i.Type) && i.Type.IsValueType ? "(*this)" : i.Type.ToDisplayString() == "Terraria.Tile" ? "this" : Translator.AnyEntity(i.Type) ? "Entity::from(this.clone())" : "this.clone()";
			case IArrayElementReferenceOperation e when IsMainTile(e.ArrayReference): return "g.grid.at(" + Expr(e.Indices[0]) + ", " + Expr(e.Indices[1]) + ")";
			case ILocalReferenceOperation or IParameterReferenceOperation or IFieldReferenceOperation or IArrayElementReferenceOperation: return Load(PlaceOf(op) ?? throw No(op));
			case IPropertyReferenceOperation p: return Property(p);
			case IUnaryOperation u: return Unary(u);
			case IBinaryOperation b: return BinaryOp(b);
			case IConversionOperation c: return Convert_(c);
			case IConditionalOperation c when Known(c.Condition) is bool k: return Expr(k ? c.WhenTrue : c.WhenFalse);
			case IConditionalOperation c: return "(if " + Expr(c.Condition) + " { " + Expr(c.WhenTrue) + " } else { " + Expr(c.WhenFalse) + " })";
			case ISimpleAssignmentOperation a: return Assign(a, true);
			case ICompoundAssignmentOperation a: return Compound(a, true);
			case IIncrementOrDecrementOperation a: return Increment(a, true);
			case IInvocationOperation i: return Invoke(i);
			case IObjectCreationOperation o: return Create(o);
			case IArrayCreationOperation a: return NewArray(a);
		}
		throw No(op, "the expression");
	}

	/// What stands for one argument of a text.
	string Word(IOperation op)
	{
		op = Bare(op);
		if (op.Type?.SpecialType == SpecialType.System_String || Facts.IsText(op.Type)) return Expr(op);
		if (op.Type != null && Translator_Prim(op.Type) is "i32" or "u8" or "i16" or "u16" or "i64" or "u32" && op.Type.TypeKind != TypeKind.Enum) return "Str::new(&(" + Expr(op) + ").to_string())";
		if (op.Type?.SpecialType is SpecialType.System_Single or SpecialType.System_Double) return "crate::given::number_" + Translator_Prim(op.Type) + "(" + Expr(op) + ")";
		throw No(op, "a word of a text");
	}
	/// Texts: a key, and what is put into it. `given::text` says what it is in the game's language.
	string Words(IOperation op)
	{
		string text(IOperation key, IEnumerable<IOperation> with)
		{
			var named = new List<string>();
			foreach (var w in with)
			{
				var b = Bare(w);
				if (IsNull(b)) continue;
				if (b is IArrayCreationOperation { Initializer: { } ai }) { foreach (var v in ai.ElementValues) named.Add("(\"\", " + Word(v) + ")"); continue; }
				if (b is IArrayCreationOperation) continue;
				if (b is IAnonymousObjectCreationOperation ao) { foreach (var v in ao.Initializers.OfType<ISimpleAssignmentOperation>()) named.Add("(\"" + ((IPropertyReferenceOperation)v.Target).Property.Name + "\", " + Word(v.Value) + ")"); continue; }
				if (Facts.IsAny(b.Type)) return "crate::given::text_with(g, &" + Expr(key) + ", " + Expr(b) + ")";
				if (b.Type is IArrayTypeSymbol { ElementType: { SpecialType: SpecialType.System_Object } }) return "crate::given::text_of_any(g, &" + Expr(key) + ", " + Expr(b) + ")";
				if (b.Type is IArrayTypeSymbol) return "crate::given::text_of(g, &" + Expr(key) + ", " + Expr(b) + ")";
				named.Add("(\"\", " + Word(b) + ")");
			}
			return "crate::given::text(g, &" + Expr(key) + ", &[" + string.Join(", ", named) + "])";
		}
		switch (op)
		{
			case IPropertyReferenceOperation { Property: { Name: "Key" }, Instance: IArrayElementReferenceOperation { ArrayReference: IFieldReferenceOperation { Field: { IsStatic: true } kf }, Indices: { Length: 1 } ki } } when Facts.IsText(op is IPropertyReferenceOperation kp ? kp.Instance.Type : null): return "crate::given::lang_key(\"" + kf.Name + "\", " + Expr(ki[0]) + ")";
			case IFieldReferenceOperation { Field: { Name: "Key" }, Instance: IArrayElementReferenceOperation { ArrayReference: IFieldReferenceOperation { Field: { IsStatic: true } kf }, Indices: { Length: 1 } ki } } when Facts.IsText(((IFieldReferenceOperation)op).Instance.Type): return "crate::given::lang_key(\"" + kf.Name + "\", " + Expr(ki[0]) + ")";
			case IArrayElementReferenceOperation { ArrayReference: IFieldReferenceOperation { Field: { IsStatic: true } lf }, Indices: { Length: 1 } li } when Facts.IsText(op.Type) && lf.ContainingType.ToDisplayString() == "Terraria.Lang": return "crate::given::lang(g, \"" + lf.Name + "\", " + Expr(li[0]) + ")";
			// The one text an object holds: it holds the key, as the state file does.
			case IFieldReferenceOperation { Field: { Name: "Key" }, Instance: IFieldReferenceOperation { Field: { Name: "ChatText" } } ck }: return PlaceOf(ck).Text + ".get()";
			case IFieldReferenceOperation { Field: { Name: "ChatText" } } ct: return "crate::given::text(g, &" + PlaceOf(ct).Text + ".get(), &[])";
			case IPropertyReferenceOperation { Property: { Name: "Value" }, Instance: { } v } when Facts.IsText(v.Type): return Expr(v);
			case IFieldReferenceOperation { Field: { Name: "Empty", IsStatic: true } ef } when Facts.IsText(ef.ContainingType): return "Str::new(\"\")";
			case IInvocationOperation i:
				string n = i.TargetMethod.ContainingType.ToDisplayString() + "." + i.TargetMethod.Name;
				// The key of a text without words of its own: the text.
				if (n == "Terraria.Localization.NetworkText.FromKey" && Bare(i.Arguments[0].Value) is IMemberReferenceOperation { Member: { Name: "Key" }, Instance: { } kt } && Facts.IsText(kt.Type) && Bare(kt) is not IArrayElementReferenceOperation)
				{
					if (Bare(kt) is IInvocationOperation { TargetMethod: { Name: "RandomFromCategory" }, Arguments: { } ca }) return "crate::given::random_from(g, " + Expr(ca[0].Value) + ", &[" + string.Join(", ", i.Arguments.Skip(1).SelectMany(a => Bare(a.Value) is IArrayCreationOperation { Initializer: { } fi } ? fi.ElementValues.AsEnumerable() : new[] { a.Value }).Select(w => "(\"\", " + Word(w) + ")")) + "])";
					if (i.Arguments.Skip(1).All(a => IsNull(Bare(a.Value)) || Bare(a.Value) is IArrayCreationOperation { Initializer: null or { ElementValues: { Length: 0 } } })) return Expr(kt);
				}
				if (n is "Terraria.Localization.Language.GetTextValue" or "Terraria.Localization.Language.GetText" or "Terraria.Localization.Language.GetTextValueWith" or "Terraria.Localization.NetworkText.FromKey") return text(i.Arguments[0].Value, i.Arguments.Skip(1).Select(a => a.Value));
				if (n == "string.Format") return "crate::given::format(g, &" + Expr(i.Arguments[0].Value) + ", &[" + string.Join(", ", i.Arguments.Skip(1).SelectMany(a => Bare(a.Value) is IArrayCreationOperation { Initializer: { } fi } ? fi.ElementValues.AsEnumerable() : new[] { a.Value }).Select(w => "(\"\", " + Word(w) + ")")) + "])";
				if (n == "Terraria.Localization.NetworkText.FromLiteral") return Expr(i.Arguments[0].Value);
				if (n is "Terraria.Localization.NetworkText.ToString" or "Terraria.Localization.LocalizedText.ToString" or "Terraria.Localization.LocalizedText.ToNetworkText" && i.Arguments.Length == 0) return Expr(i.Instance);
				if (n is "Terraria.Localization.LocalizedText.Format" or "Terraria.Localization.LocalizedText.FormatWith" or "Terraria.Localization.LocalizedText.ToNetworkText" or "Terraria.Localization.NetworkText.FromFormattable") { var f = i.Instance ?? i.Arguments[0].Value; return "crate::given::format(g, &" + Expr(f) + ", &[" + string.Join(", ", (i.Instance == null ? i.Arguments.Skip(1) : i.Arguments).SelectMany(a => Bare(a.Value) is IArrayCreationOperation { Initializer: { } fi } ? fi.ElementValues.AsEnumerable() : new[] { a.Value }).SelectMany(w => Bare(w) is IAnonymousObjectCreationOperation ao ? ao.Initializers.OfType<ISimpleAssignmentOperation>().Select(v => "(\"" + ((IPropertyReferenceOperation)v.Target).Property.Name + "\", " + Word(v.Value) + ")") : new[] { "(\"\", " + Word(w) + ")" })) + "])"; }
				if (n is "Terraria.Lang.GetItemName" or "Terraria.Lang.GetItemNameValue") return "crate::given::item_name(g, " + Expr(i.Arguments[0].Value) + ")";
				if (n == "Terraria.Lang.GetNPCName") return "crate::given::npc_name(g, " + Expr(i.Arguments[0].Value) + ")";
				if (n == "Terraria.Lang.GetProjectileName") return "crate::given::projectile_name(g, " + Expr(i.Arguments[0].Value) + ")";
				// What somebody reads: the client shows it (sync.rs, effects.rs).
				if (n is "Terraria.Chat.ChatHelper.BroadcastChatMessage" or "Terraria.Chat.ChatHelper.SendChatMessageToClient" or "Terraria.Chat.ChatHelper.DisplayMessage") return InOrder(i, l => "crate::sync::" + Translator.Snake(i.TargetMethod.Name) + "(g, " + string.Join(", ", l) + ")");
				if (n == "Terraria.Main.NewText" && i.TargetMethod.Parameters[0].Type.SpecialType == SpecialType.System_String) return "crate::sync::new_text" + (i.TargetMethod.Parameters.Length == 2 ? "_in" : "") + "(g, " + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
				if (n == "Terraria.CombatText.NewText") return "crate::effects::combat_text(g, " + string.Join(", ", i.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => a.Parameter.Name is "text" or "amount" ? Word(a.Value) : Expr(a.Value))) + ")";
				if (n == "Terraria.GameContent.Drawing.ParticleOrchestrator.SpawnParticlesDirect") return "crate::effects::particles_here(g, " + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
				if (n == "Terraria.GameContent.Drawing.ParticleOrchestrator.RequestParticleSpawn" || n is "Terraria.GameContent.Drawing.ParticleOrchestrator.BroadcastOrRequestParticleSpawn" or "Terraria.GameContent.Drawing.ParticleOrchestrator.BroadcastParticleSpawn") return "crate::effects::particles(g, " + (i.TargetMethod.Name[0] == 'R' ? "" : "false, ") + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + (i.TargetMethod.Name[0] == 'R' ? ")" : ", None)");
				if (Facts.Play && n is "Terraria.Item.GetDrawHitbox" or "Terraria.Player.GetItemDrawFrame") return "crate::given::item_frame(g, " + Expr(i.Arguments[0].Value) + ")";
				return null;
		}
		return null;
	}

	/// Streams, `Guid` and `DateTime`: what the code of the files uses of them, or null.
	string Files(IOperation op)
	{
		switch (op)
		{
			case IConversionOperation { Type: { } rt } rc when Facts.RoomFeedback(rt):
				if (Facts.RoomFeedback(rc.Operand.Type)) return Expr(rc.Operand);
				return rc.Operand is IFieldReferenceOperation { Field: { Name: "WithText" or "WithoutText" } rf } ? rf.Name == "WithText" ? "Some(true)" : "Some(false)" : IsNull(rc.Operand) ? "None" : throw No(rc, "a room check with pictures");
			case IPropertyReferenceOperation rp when Facts.RoomFeedback(rp.Property.ContainingType): return rp.Property.Name == "StopOnFail" ? "true" : Expr(rp.Instance) + ".unwrap_or_default()";
			case IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals } rq when Facts.RoomFeedback(Bare(rq.LeftOperand).Type) && IsNull(rq.RightOperand): return Expr(Bare(rq.LeftOperand)) + (rq.OperatorKind == BinaryOperatorKind.Equals ? ".is_none()" : ".is_some()");
			case IInvocationOperation ri when Facts.RoomFeedback(ri.TargetMethod.ContainingType): return "()";
			case IObjectCreationOperation { Arguments: { Length: 0 }, Initializer: null } wo when Facts.Scribble(wo.Type): return wo.Type.Name + "::new()";
			case IPropertyReferenceOperation { Property: { Name: "Count" } } wc when Facts.Scribble(wc.Property.ContainingType): return Receiver(wc.Instance) + ".count()";
			case IPropertyReferenceOperation { Property: { IsIndexer: true } } wx when Facts.Scribble(wx.Property.ContainingType): return Receiver(wx.Instance) + ".has(" + Expr(wx.Arguments[0].Value) + ")";
			case IInvocationOperation wi when Facts.Scribble(wi.TargetMethod.ContainingType): return Receiver(wi.Instance) + "." + Translator.Snake(wi.TargetMethod.Name) + "(" + string.Join(", ", wi.Arguments.Select(a => Expr(a.Value))) + ")";
			case IInvocationOperation { TargetMethod: { Name: "GetValues" }, Arguments: { Length: 1 } } vi when vi.TargetMethod.ContainingType.SpecialType == SpecialType.System_Enum && Bare(vi.Arguments[0].Value) is ITypeOfOperation { TypeOperand: { TypeKind: TypeKind.Enum } vt }:
				return "Arr::<" + Translator_Prim(vt) + ">::from_vec(vec![" + string.Join(", ", vt.GetMembers().OfType<IFieldSymbol>().Where(f => f.HasConstantValue).Select(f => Convert.ToDecimal(f.ConstantValue)).OrderBy(v => v)) + "])";
			case IConversionOperation { Type: IArrayTypeSymbol { ElementType: { TypeKind: TypeKind.Enum } } } vc when vc.Operand is IInvocationOperation { TargetMethod: { Name: "GetValues" } }: return Files(vc.Operand);
			// The files themselves (files.rs).
			case IConditionalOperation { WhenFalse: { } wf } fo when Facts.IsStream(fo.Type) && Bare(wf) is IObjectCreationOperation { Type: { Name: "FileStream" } } fs: return "crate::files::open(&" + Expr(fs.Arguments[0].Value) + ")";
			case IInvocationOperation fi when fi.TargetMethod.ContainingType.ToDisplayString() + "." + fi.TargetMethod.Name is "Terraria.Utilities.FileUtilities.Exists" or "Terraria.Utilities.FileUtilities.GetFileName" or "System.IO.File.GetCreationTime" or "System.IO.File.GetLastWriteTimeUtc": return "crate::files::" + Translator.Snake(fi.TargetMethod.Name) + "(" + string.Join(", ", fi.Arguments.Where(a => a.Parameter.Name != "cloud").Select(a => (a.Parameter.Type.SpecialType == SpecialType.System_String ? "&" : "") + Expr(a.Value))) + ")";
			case IInvocationOperation fi when fi.TargetMethod.ContainingType.ToDisplayString() + "." + fi.TargetMethod.Name is "Terraria.Main.GetWorldPathFromName" or "Terraria.Main.GetPlayerPathFromName": return "crate::files::" + Translator.Snake(fi.TargetMethod.Name) + "(g, &" + Expr(fi.Arguments[0].Value) + ")";
			case IInvocationOperation { TargetMethod: { Name: "GetPlayTime" } } pt when pt.TargetMethod.ContainingType.ToDisplayString() == "Terraria.IO.PlayerFileData": return "crate::files::get_play_time(g, &" + Expr(pt.Instance) + ")";
			case IInvocationOperation { TargetMethod: { Name: "Save" } } sf when sf.TargetMethod.ContainingType.ToDisplayString() == "Terraria.IO.FavoritesFile": return "crate::files::save_favorites(&" + (sf.Instance is IInstanceReferenceOperation ? "this" : Expr(sf.Instance)) + ")";
			case IInvocationOperation es when es.TargetMethod.ContainingType.ToDisplayString() + "." + es.TargetMethod.Name == "Terraria.UI.ItemSlot.CanEquipInArmorSlot": return "crate::given::can_equip_in_armor_slot(g, " + string.Join(", ", es.Arguments.Select(a => (a.Value.Type.IsReferenceType ? "&" : "") + Expr(a.Value))) + ")";
			case IFieldReferenceOperation { Field: { Name: "waterLine" or "lavaLine" } } gl when Facts.Play && gl.Field.ContainingType.ToDisplayString() == "Terraria.WorldBuilding.GenVars": return "g." + Translator.Snake(gl.Field.Name) + ".get()";
			case IPropertyReferenceOperation { Property: { Name: "IsValid" } } si2 when si2.Property.ContainingType.ToDisplayString() == "ReLogic.Utilities.SlotId": return Expr(si2.Instance) + ".is_valid()";
			case IInvocationOperation si3 when si3.TargetMethod.ContainingType.ToDisplayString() == "ReLogic.Utilities.SlotId" && si3.TargetMethod.Name is "ToFloat" or "FromFloat": return si3.Instance != null ? Expr(si3.Instance) + ".to_float()" : "SlotId::from_float(" + Expr(si3.Arguments[0].Value) + ")";
			case IPropertyReferenceOperation { Property: { Name: "Ticks" } } tt when tt.Property.ContainingType.ToDisplayString() == "System.TimeSpan": return Expr(tt.Instance) + ".ticks";
			case IObjectCreationOperation { Arguments: { Length: 1 } } to when to.Type.ToDisplayString() == "System.TimeSpan" && to.Arguments[0].Value.Type.SpecialType == SpecialType.System_Int64: return "TimeSpan { ticks: " + Expr(to.Arguments[0].Value) + " }";
			// A list of things the state does not hold is empty.
			case IInvocationOperation { TargetMethod: { Name: "Clear" }, Instance: { } li } when Facts.IsCut(li.Type) && Kind(li.Type) != null && Pure(li): return "()";
			case IInvocationOperation { TargetMethod: { Name: "ToString", ContainingType: { SpecialType: SpecialType.System_Int32 } }, Arguments: { Length: 0 } } ti: return "Str::new(&(" + Expr(ti.Instance) + ").to_string())";
			case IInvocationOperation { TargetMethod: { Name: "Split" } } si when si.TargetMethod.ContainingType.SpecialType == SpecialType.System_String && si.Arguments.Length == 1 && Bare(si.Arguments[0].Value) is IArrayCreationOperation { Initializer: { ElementValues: { Length: 1 } sv } }: return "crate::given::split(&" + Expr(si.Instance) + ", " + Expr(sv[0]) + ")";
			case IInvocationOperation ci when ci.TargetMethod.ContainingType.ToDisplayString() == "Terraria.Utils" && ci.TargetMethod.Name == "Count" && ci.TargetMethod.IsGenericMethod: return "crate::given::count(&" + Expr(ci.Arguments[0].Value) + ", " + Expr(ci.Arguments[1].Value) + ")";
			case IInvocationOperation ts when ts.TargetMethod.ContainingType.ToDisplayString() + "." + ts.TargetMethod.Name is "Terraria.Utils.TrimUserString" or "Terraria.IO.WorldFileData.TranslateSeed": return "crate::given::" + Translator.Snake(ts.TargetMethod.Name) + "(" + string.Join(", ", ts.Arguments.Select(a => Expr(a.Value))) + ")";
			case IInvocationOperation ch when ch.TargetMethod.ContainingType.ToDisplayString() + "." + ch.TargetMethod.Name == "Terraria.WorldGen.SecretSeed.Check": return "crate::given::is_secret_seed(&" + Expr(ch.Instance) + ", &" + Expr(ch.Arguments[0].Value) + ")";
			// The record of the passes stays the text it is in the file.
			case IInvocationOperation ms when ms.TargetMethod.ContainingType.ToDisplayString() + "." + ms.TargetMethod.Name == "Terraria.WorldBuilding.WorldManifest.Serialize" && ms.Instance is IFieldReferenceOperation { Field: { Name: "Manifest" } }: return "g.manifest()";
			case IPropertyReferenceOperation { Property: { Name: "BaseStream" } } b when Facts.IsStream(b.Type): return Expr(b.Instance);
			case IPropertyReferenceOperation { Property: { Name: "Writer" or "Reader" } } b when b.Property.ContainingType.Name == "NetPacket": return Expr(b.Instance);
			case IPropertyReferenceOperation { Property: { Name: "Position" or "Length" } } p when Facts.IsStream(p.Property.ContainingType): return Receiver(p.Instance) + "." + Translator.Snake(p.Property.Name) + "()";
			case IPropertyReferenceOperation { Property: { Name: "Now" or "UtcNow" or "Ticks" or "Day" or "Month" } } d when d.Property.ContainingType.ToDisplayString() == "System.DateTime" && !(d.Property.Name == "Ticks" && d.Instance is IPropertyReferenceOperation):
				return d.Instance == null ? "DateTime::" + Translator.Snake(d.Property.Name) + "()" : Expr(d.Instance) + "." + Translator.Snake(d.Property.Name) + "()";
			case IFieldReferenceOperation { Field: { Name: "Empty" } } g when g.Field.ContainingType.ToDisplayString() == "System.Guid": return "Guid::default()";
			case IObjectCreationOperation o when o.Type.ToDisplayString() == "System.Guid" && o.Arguments.Length == 1 && o.Arguments[0].Value.Type is IArrayTypeSymbol: return "Guid::new(" + Expr(o.Arguments[0].Value) + ")";
			case IObjectCreationOperation o when Facts.IsStream(o.Type):
				if (o.Type.Name.StartsWith("Binary") && o.Arguments.Length == 1) return Expr(Bare(o.Arguments[0].Value));
				if (o.Arguments.Length == 0 || o.Arguments.Length == 1 && o.Arguments[0].Parameter.Name == "capacity") return "Stream::new()";
				throw No(o, "a stream made from this");
			case IInvocationOperation i when Facts.IsStream(i.TargetMethod.ContainingType):
				string n = i.TargetMethod.Name, s = Receiver(i.Instance);
				if (n is "Close" or "Flush" or "Dispose") return "()";
				if (n != "Write") return n.StartsWith("Read") && n != "Read" ? s + "." + Translator.Snake(n) + "(" + string.Join(", ", i.Arguments.Select(a => Expr(a.Value))) + ")" : throw No(i, "the stream method " + n);
				var ty = i.TargetMethod.Parameters[0].Type;
				if (ty is IArrayTypeSymbol { ElementType: { SpecialType: SpecialType.System_Byte } }) return s + (i.Arguments.Length == 1 ? ".write_bytes(&" : ".write_part(&") + string.Join(", ", i.Arguments.Select(a => Expr(a.Value))) + ")";
				return s + ".write_" + (ty.SpecialType == SpecialType.System_String ? "str" : Translator_Prim(ty) ?? throw No(i, "writing this")) + "(" + Expr(i.Arguments[0].Value) + ")";
			case IInvocationOperation i when i.TargetMethod.ContainingType.ToDisplayString() == "System.Guid":
				return i.TargetMethod.Name switch { "NewGuid" => "Guid::random()", "ToByteArray" => Expr(i.Instance) + ".to_byte_array()", "ToString" when i.Arguments.Length == 0 => "Str::new(&" + Expr(i.Instance) + ".to_string())", _ => throw No(i, "the Guid method " + i.TargetMethod.Name) };
			case IInvocationOperation { TargetMethod: { Name: "ToString" }, Arguments: { Length: 1 } } ds when ds.TargetMethod.ContainingType.ToDisplayString() == "System.DateTime": return "crate::given::date(&" + Expr(ds.Instance) + ", " + Expr(ds.Arguments[0].Value) + ")";
			case IInvocationOperation { TargetMethod: { Name: "ToString" }, Arguments: { Length: 1 }, Parent: IExpressionStatementOperation } fs2 when fs2.TargetMethod.ContainingType.SpecialType == SpecialType.System_Single && Pure(fs2.Instance): return "()";
			case IInvocationOperation i when i.TargetMethod.ContainingType.ToDisplayString() == "System.DateTime" && i.TargetMethod.Name is "ToBinary" or "FromBinary":
				return i.Instance != null ? Expr(i.Instance) + ".to_binary()" : "DateTime::from_binary(" + Expr(i.Arguments[0].Value) + ")";
		}
		return null;
	}

	/// Calls with a fixed answer or no effect during generation (see Facts), or null.
	string Special(IInvocationOperation i)
	{
		var m = i.TargetMethod;
		string name = m.ContainingType.ToDisplayString() + "." + m.Name;
		if (Facts.Play) return PlaySpecial(i, m, name);
		if (Facts.Answers.TryGetValue(name, out string answer))
		{
			string e = Effects(i.Arguments.Select(a => a.Value));
			return e == "" ? answer : "{\n" + e + answer + "\n}";
		}
		if (name == "Terraria.IO.GameConfiguration.Get") return _t.PassSetting(Pass, m, (string)i.Arguments[0].Value.ConstantValue.Value, i.Syntax);
		if (name == "Terraria.WorldBuilding.WorldGenConfiguration.CreateBiome" && i.Arguments.Length == 0) return _t.Biome((INamedTypeSymbol)m.TypeArguments[0], i.Syntax);
		// Nothing makes a tile entity while a world is made (given.rs), so none is found and none has to go.
		if (m.Name == "TryGetAt" && m.ContainingType.ToDisplayString() == "Terraria.DataStructures.TileEntity") { Args(i.Arguments); return "crate::given::tile_entity_at(" + string.Join(", ", i.Arguments.Take(2).Select(a => Expr(a.Value))) + ")"; }
		if (m.Name == "Kill" && m.IsStatic && (m.ContainingType.Name == "TileEntityType" || m.ContainingType.ToDisplayString().StartsWith("Terraria.GameContent.Tile_Entities."))) { string e = Effects(i.Arguments.Select(a => a.Value)); return e == "" ? "()" : "{\n" + e + "}"; }
		// The progress of the dungeon: the text's key, and the value after it as in the method.
		if (name == "Terraria.GameContent.Generation.Dungeon.DungeonUtils.UpdateDungeonProgress")
		{
			var pv = i.Arguments.First(a => a.Parameter.Name == "percentile").Value; var pt = i.Arguments.First(a => a.Parameter.Name == "debugString").Value;
			return "{\nlet p_ = " + Cast(Expr(pv), "f32", "f64", i) + ";\ng.progress.text(\"" + TextKey(pt) + "\");\ng.progress.set_f64(p_);\n}";
		}
		if (name == "Terraria.WorldGen.TownNPCPositionsCleanup") { _t.MethodName(m.ContainingType.GetMembers("Scan3By3").OfType<IMethodSymbol>().Single()); return "crate::given::town_npc_positions_cleanup(g, " + Expr(i.Arguments[0].Value) + ")"; }
		// Small animals, dust and colours: given.rs has what they draw.
		if (name == "Terraria.WorldGen.KillTile_DropBait") { _t.NpcSlots(i.Syntax); return "crate::given::kill_tile_drop_bait(g, " + string.Join(", ", i.Arguments.Select(a => Expr(a.Value))) + ")"; }
		if (name == "Terraria.NPC.CountNPCS") return "crate::given::npc_count(g, &[" + Expr(i.Arguments[0].Value) + "])";
		// "A meteorite has landed!": nobody is there to read it.
		if (name == "Terraria.Chat.ChatHelper.BroadcastChatMessage") return "()";
		if (name == "Terraria.WorldGen.paintEffect") return "crate::given::paint_effect(g)";
		if (name == "Terraria.WorldGen.coatingColors") return "crate::given::coats(g, " + string.Join(", ", i.Arguments.Select(a => Expr(a.Value))) + ")";
		if (name == "Terraria.WorldGen.paintCoatEffect") return "crate::given::paint_coat_effect(g, " + string.Join(", ", i.Arguments.Skip(2).Select(a => Expr(a.Value))) + ")";
		if (name is "Terraria.Item.Clone" or "Terraria.Item.DeepClone") return Receiver(i.Instance) + ".copy()";
		if (name == "Terraria.Collision.EmptyTile") return "crate::given::empty_tile(g, " + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
		if (name is "Terraria.Item.SetDefaults" or "Terraria.Item.Prefix" && i.Arguments.Skip(1).All(a => a.ArgumentKind == ArgumentKind.DefaultValue))
		{
			if (m.Name == "SetDefaults") _t.ItemTables(i.Syntax);
			return "crate::items::" + Translator.Snake(m.Name) + "(g, &" + Receiver(i.Instance) + ", " + Expr(i.Arguments[0].Value) + ")";
		}
		if (name == "Terraria.NPC.NewNPC" && i.Arguments.Skip(4).All(a => a.ArgumentKind == ArgumentKind.DefaultValue)) { _t.NpcSlots(i.Syntax); return "crate::given::new_npc(g, " + string.Join(", ", i.Arguments.Skip(1).Take(3).Select(a => Expr(a.Value))) + ")"; }
		if (name == "Terraria.Projectile.NewProjectile")
			return "{\n" + Effects(i.Arguments.Where(a => a.Parameter.Name != "Type").Select(a => a.Value)) + "crate::given::new_projectile(" + Expr(i.Arguments.First(a => a.Parameter.Name == "Type").Value) + ")\n}";
		if (Facts.Silent.Contains(m.ContainingType.ToDisplayString()) || Facts.SilentMethods.Contains(name))
		{
			if (!(i.Parent is IExpressionStatementOperation)) return m.ReturnsVoid ? throw No(i) : null;
			string e = Effects(i.Arguments.Select(a => a.Value));
			return e == "" ? "()" : "{\n" + e + "}";
		}
		return null;
	}

	/// What computing a value the state does not hold (a text, a sound) does on the way: only what it is made of counts.
	string Outside(IOperation op)
	{
		if (Pure(op)) return "";
		op = Bare(op);
		if (op is IDelegateCreationOperation) return "";
		if (op is IArrayCreationOperation { Initializer: { } ai }) return string.Concat(ai.ElementValues.Select(Outside));
		if (op is IInvocationOperation i && (Facts.IsCut(i.TargetMethod.ContainingType) || Facts.IsCut(i.Type))) return (i.Instance == null ? "" : Outside(i.Instance)) + string.Concat(i.Arguments.Select(a => Outside(a.Value)));
		if (op is IObjectCreationOperation o && Facts.IsCut(o.Type)) return string.Concat(o.Arguments.Select(a => Outside(a.Value)));
		if (op is IMemberReferenceOperation { Instance: { } mi } m && Facts.IsCut(m.Member.ContainingType)) return Outside(mi);
		return Effects(new[] { op });
	}

	/// Calls of the running game that are not translated as calls: messages become sync events, sounds and dust become noted effects.
	/// Library calls that start values use.
	string StartSpecial(IInvocationOperation i)
	{
		string name = i.TargetMethod.ContainingType.ToDisplayString() + "." + i.TargetMethod.Name;
		if (i.TargetMethod.Name == "ToString" && i.Arguments.Length == 0 && i.Instance is { ConstantValue: { HasValue: true, Value: var cv }, Type: { TypeKind: TypeKind.Enum } et })
			return "Str::new(\"" + et.GetMembers().OfType<IFieldSymbol>().First(f => f.HasConstantValue && Equals(f.ConstantValue, cv)).Name + "\")";
		if (i.TargetMethod.Name == "GetHashCode" && i.Instance is IInvocationOperation { TargetMethod: { Name: "NewGuid" } }) return "crate::given::new_hash()";
		if (name == "System.Array.Copy" && i.Arguments.Length == 3) return "crate::given::copy_array(&" + Expr(Bare(i.Arguments[0].Value)) + ", &" + Expr(Bare(i.Arguments[1].Value)) + ", " + Expr(i.Arguments[2].Value) + ")";
		if (i.TargetMethod.Name == "CopyTo" && i.Instance != null && Bare(i.Instance).Type is IArrayTypeSymbol { Rank: 1 } && i.Arguments[1].Value.ConstantValue.Value is 0) return "{\nlet c_ = " + Expr(Bare(i.Instance)) + ";\ncrate::given::copy_array(&c_, &" + Expr(Bare(i.Arguments[0].Value)) + ", c_.len())\n}";
		if (name == "Terraria.Utils.MapArray") return "{\nlet f_: " + _t.Type(i.TargetMethod.Parameters[1].Type, i.Syntax) + " = " + Expr(i.Arguments[1].Value) + ";\ncrate::given::map_array(&" + Expr(i.Arguments[0].Value) + ", |x_| f_.f()(g, x_))\n}";
		if (name == "Terraria.GameContent.Items.ItemVariants.VariantEntry.AnyConditionMet") return "crate::given::variant_wanted(g, &" + Receiver(i.Instance) + ")";
		if (name == "Terraria.ID.ContentSamples.CreativeHelper.SetCreativeMenuOrder") return "crate::given::set_creative_menu_order(g, " + _t.Method(i.TargetMethod.ContainingType.GetTypeMembers("ItemGroupAndOrderInGroup")[0].InstanceConstructors.Single(c => c.Parameters.Length == 1), i.Syntax) + ")";
		if (name == "Terraria.DataStructures.ArmorSetBonuses.BuildLookup") return "crate::given::build_set_lookup(g)";
		if (name == "Terraria.GameContent.Creative.CreativeItemSacrificesCatalog.Initialize") return "crate::given::research_counts(&" + Receiver(i.Instance) + ", include_str!(\"sacrifices.txt\"), " + _t.NameOf(_t.ItemIds, i.Syntax).Replace("search_name", "search_id") + ")";
		// What somebody can say: every text whose key starts so and whose conditions hold (`Lang.CreateDialogFilter`).
		if (name is "Terraria.Localization.Language.SelectRandom" or "Terraria.Localization.Language.FindAll" && Bare(i.Arguments[0].Value) is IInvocationOperation { TargetMethod: { Name: "CreateDialogFilter" } } df && i.Arguments.Skip(1).All(a => a.IsImplicit || IsNull(Bare(a.Value))))
			return "crate::given::" + (name.EndsWith("FindAll") ? "find_texts" : "select_text") + "(g, &" + Expr(df.Arguments.Single(a => a.Parameter.Ordinal == 0).Value) + ", " + Expr(df.Arguments.Single(a => a.Parameter.Ordinal == 1).Value) + ")";
		if (name == "Terraria.Localization.Language.GetCategorySize") return "crate::given::category_size(g, &" + Expr(i.Arguments[0].Value) + ")";
		if (name == "Terraria.Localization.Language.RandomFromCategory") return "crate::given::random_from(g, " + Expr(i.Arguments[0].Value) + ", &[])";
		// The connection (crate::net): packets of the net modules, and what NetWire.cs names.
		if (i.TargetMethod.IsExtern && i.TargetMethod.ContainingType.Name == "Wire") return "crate::net::" + Translator.Snake(i.TargetMethod.Name) + "(" + string.Join(", ", Args(i.Arguments).Select(a => a.Item2).Prepend("g")) + ")";
		if (name == "Terraria.Net.NetModule.CreatePacket") return "crate::net::packet(" + Module(i.TargetMethod.TypeArguments[0]) + ")";
		if (i.TargetMethod.ContainingType.ToDisplayString() == "Terraria.Net.NetManager") return InOrder(i, l => "crate::net::" + Translator.Snake(i.TargetMethod.Name) + (i.TargetMethod.Name == "Broadcast" && i.TargetMethod.Parameters.Length == 3 ? "_if" : "") + "(g, " + string.Join(", ", l) + ")");
		if (name == "Terraria.Localization.NetworkText.Serialize") return "crate::net::write_text(g, &" + Expr(i.Instance) + ", &" + Expr(i.Arguments[0].Value) + ")";
		if (name is "Terraria.Localization.NetworkText.Deserialize" or "Terraria.Localization.NetworkText.DeserializeLiteral") return "crate::net::read_text(g, &" + Expr(i.Arguments[0].Value) + ")";
		if (name is "Terraria.Utils.WritePackedVector2") return "crate::net::write_packed(&" + Expr(i.Arguments[0].Value) + ", " + Expr(i.Arguments[1].Value) + ")";
		if (name is "Terraria.Utils.ReadPackedVector2") return "crate::net::read_packed(&" + Expr(i.Arguments[0].Value) + ")";
		if (name == "Terraria.NetMessage.DecompressTileBlock") return "crate::net::read_tile_block(g, " + Expr(i.Arguments[0].Value) + ")";
		// Alt and a click names an item in the chat box, which is the client's.
		if (name == "Terraria.UI.Chat.ChatManager.AddChatText") return "false";
		if (name == "Terraria.GameContent.QuickStacking.AddToListyArray") return "crate::given::add_to_listy_array(" + string.Join(", ", i.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => a.Parameter.RefKind == RefKind.Ref ? "&" + PlaceOf(a.Value).Text : Expr(a.Value))) + ")";
		if (name == "Terraria.GameContent.Creative.CreativeUI.IsShowingResearchMenu") return "crate::given::research_menu(g)";
		if (name == "Terraria.Localization.Language.Exists") return "crate::given::text_exists(&" + Expr(i.Arguments[0].Value) + ", include_str!(\"bestiary_texts.txt\"))";
		if (name == "Terraria.GameContent.Creative.CreativePowerManager.Register") return Power(i);
		if (name == "Terraria.GameContent.Creative.CreativePowerManager.GetPower") return "crate::given::power(&" + Receiver(i.Instance) + ", " + _t.Test((INamedTypeSymbol)i.TargetMethod.TypeArguments[0]) + ")";
		if (i.TargetMethod.Name == "GetShaderIdFromItemId") return "crate::given::" + (i.TargetMethod.ContainingType.Name == "HairShaderDataSet" ? "hair_" : "") + "dye_id(" + Expr(i.Arguments[0].Value) + ")";
		// Which number a kind of tile entity has is known here (`given::entity_id`).
		if (i.TargetMethod.Name == "RegisterTileEntityID" && i.TargetMethod.ContainingType.IsGenericType) return "()";
		if (name == "Terraria.GameContent.LeashedEntity.Registry.Register" && i.TargetMethod.IsGenericMethod)
		{
			var kind = (INamedTypeSymbol)i.TargetMethod.TypeArguments[0]; var add = i.TargetMethod.ContainingType.GetMembers("Register").OfType<IMethodSymbol>().Single(m => !m.IsGenericMethod);
			if (!kind.InstanceConstructors.All(c => c.IsImplicitlyDeclared)) throw No(i, "a kind with a constructor");
			return "{\nlet o_ = " + _t.Fresh(kind, i.Syntax) + ";\n" + _t.Method(add, i.Syntax) + "(g, o_.clone());\no_\n}";
		}
		if (name == "System.Activator.CreateInstance" && i.Arguments[0].Value is IInvocationOperation { TargetMethod: { Name: "GetType" } } && _m.ContainingType is { } fam) return _t.SameKind(fam, "this", i.Syntax);
		if (_t.Skipped(i.TargetMethod)) return "()";
		if (name == "System.Convert.ToString" && i.Arguments.Length == 1 && Translator_Prim(i.Arguments[0].Value.Type) == "i32") return "Str::new(&(" + Expr(i.Arguments[0].Value) + ").to_string())";
		if (i.TargetMethod.Name == "GetBytes" && i.Instance is IObjectCreationOperation { Type: { Name: "UnicodeEncoding" }, Arguments: { Length: 0 } } && i.Arguments[0].Value.ConstantValue.Value is string text)
			return "Arr::<u8>::from_vec(vec![" + string.Join(", ", System.Text.Encoding.Unicode.GetBytes(text)) + "])";
		if (name == "System.IO.Path.Combine" && i.Arguments.Length == 2) return "crate::given::join(&[&" + Expr(i.Arguments[0].Value) + ", &Str::new(\"/\"), &" + Expr(i.Arguments[1].Value) + "])";
		if (name == "System.Linq.Enumerable.Empty") return "List::<" + _t.Type(i.TargetMethod.TypeArguments[0], i.Syntax) + ">::new()";
		if (name == "System.Linq.Enumerable.Range") return "crate::given::range(" + Expr(i.Arguments[0].Value) + ", " + Expr(i.Arguments[1].Value) + ")";
		if (name == "Terraria.GameContent.Metadata.TileMaterials.DeserializeEmbeddedResource") return _t.Resource((string)i.Arguments[0].Value.ConstantValue.Value, i.TargetMethod.TypeArguments[0], i.Syntax);
		if (i.TargetMethod.Name == "GetName" && i.Instance is IFieldReferenceOperation { Field: { Name: "Search", ContainingType: var named } }) return _t.NameOf(named, i.Syntax) + "(" + Expr(i.Arguments[0].Value) + ")";
		if (i.TargetMethod.Name == "GetId" && i.Instance is IFieldReferenceOperation { Field: { Name: "Search", ContainingType: var ids } }) return "(match (" + Expr(i.Arguments[0].Value) + ").0.as_deref().unwrap_or(\"\") {\n" + _t.Names(ids, i.Syntax) + "_ => throw(\"KeyNotFoundException\"),\n})";
		return null;
	}
	static bool Windowed(IOperation op) => op is IFieldReferenceOperation { Field: { IsStatic: false, Name: "CameraModifiers" } f } && f.ContainingType.ToDisplayString() == "Terraria.Main";
	string PlaySpecial(IInvocationOperation i, IMethodSymbol m, string name)
	{
		bool unused = i.Parent is IExpressionStatementOperation;
		if (unused && Words(i) is string said) return said;
		// It only writes to the log.
		if (name.StartsWith("Terraria.ID.SetFactory.CreateCustomSet"))
		{
			var ty = m.TypeArguments[0]; var pairs = (i.Arguments[1].Value is IArrayCreationOperation { Initializer: { } ie } ? ie.ElementValues : System.Collections.Immutable.ImmutableArray<IOperation>.Empty).Select(v => v is IConversionOperation { Type: { SpecialType: SpecialType.System_Object } } c ? c.Operand : v).ToList();
			// Unboxing gives exactly the type that was boxed; `Convert.ChangeType` does not change one that is right already.
			string Item(IOperation v) => IsNull(v) ? "Default::default()" : ty.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T ? "Some(" + Expr(v) + ")" : Translator_Prim(ty) is string p && Translator_Prim(v.Type) != p ? throw No(v, "a set's value of another type") : Expr(v);
			return "crate::given::custom_set(&" + Receiver(i.Instance) + ", " + Expr(i.Arguments[0].Value) + ", vec![" + string.Join(", ", Enumerable.Range(0, pairs.Count / 2).Select(k => "((" + Expr(pairs[2 * k]) + ") as usize, " + Item(pairs[2 * k + 1]) + ")")) + "])";
		}
		if (name == "Terraria.Testing.Invariant.Assert" && i.Arguments.All(a => Outside(a.Value) == "")) return "()";
		if (name == "Terraria.GameContent.EmergencyStacking.Group.Contains") return "crate::given::stack_group_has(g, &" + Receiver(i.Instance) + ", &" + Expr(i.Arguments[0].Value) + ", " + _t.Method(((IMethodSymbol)i.TargetMethod).Parameters[0].Type.GetMembers("OnlyNeedOneInInventory").OfType<IMethodSymbol>().Single(), i.Syntax) + ")";
		if (name is "Terraria.Netplay.GetSectionX" or "Terraria.Netplay.GetSectionY") return "(" + Expr(i.Arguments[0].Value) + " / " + (m.Name == "GetSectionX" ? "200" : "150") + "i32)";
		// The texts are the client's: a name is its category and number, as the names of town NPCs.
		if (name == "Terraria.Lang.GetNPCNameValue") return "crate::given::npc_name(g, " + Expr(i.Arguments[0].Value) + ")";
		// Dust and gore are made for whoever draws them, and only if somebody does (effects.rs).
		if (name is "Terraria.Dust.NewDust" or "Terraria.Gore.NewGore") return InOrder(i, l => "crate::effects::" + Translator.Snake(m.Name) + "(g, " + string.Join(", ", l.Prepend(_t.Method(m, i.Syntax))) + ")");
		if (name == "Terraria.Rain.GetRainFallVelocity") return "crate::given::rain_velocity(g)";
		// The game has one thread: the change is made at once, with a stream of its own as on vanilla's thread, then what the main thread would do.
		if (name == "Terraria.WorldGen.TransformWorldOnBackgroundThread") return "{\nlet transform_: " + _t.Type(i.TargetMethod.Parameters[0].Type, i.Syntax) + " = " + Expr(i.Arguments[0].Value) + ";\nlet then_: " + _t.Type(i.TargetMethod.Parameters[1].Type, i.Syntax) + " = " + Expr(i.Arguments[1].Value) + ";\ncrate::given::transform_world(g, transform_, then_)\n}";
		// Nothing was generated here, so no dungeon of this run is known.
		if (m.ContainingType.ToDisplayString() == "Terraria.Audio.SoundEngine" && m.Name.StartsWith("Play") && m.Parameters.Length > 0)
		{
			var sa = i.Arguments.OrderBy(a => a.Parameter.Ordinal).Where(a => a.Parameter.Type.ToDisplayString() is not ("Terraria.Audio.SoundPlayOverrides" or "Terraria.Audio.ActiveSound.LoopedPlayCondition")).ToList();
			string how = Translator_Prim(m.Parameters[0].Type) != null ? "sound_of" : m.Name == "PlaySound" ? "sound" : "tracked_sound";
			string heard = "crate::effects::" + how + "_" + (m.Parameters.Length > 1 && m.Parameters[1].Type.Name == "Vector2" ? "at" : how == "tracked_sound" ? "everywhere" : "near") + "(g, " + string.Join(", ", sa.Select(a => (Translator_Prim(a.Parameter.Type) == null && a.Parameter.Type.Name != "Vector2" ? "&" : "") + Expr(a.Value))) + ")";
			return unused || how == "tracked_sound" || m.ReturnsVoid ? heard : "{\n" + heard + ";\nCut\n}";
		}
		if (name == "Terraria.Graphics.Light.ILightingEngine.AddLight") return "crate::tell::light(g, " + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
		if (name == "System.BitConverter.SingleToInt32Bits") return "((" + Expr(i.Arguments[0].Value) + ").to_bits() as i32)";
		if (name == "System.BitConverter.DoubleToInt64Bits") return "((" + Expr(i.Arguments[0].Value) + ").to_bits() as i64)";
		if (i.TargetMethod.IsExtern && i.TargetMethod.ContainingType.Name == "HostWrite") return "crate::tell::" + Translator.Snake(i.TargetMethod.Name) + "(" + string.Join(", ", Args(i.Arguments).Select(a => a.Item2).Prepend("g")) + ")";
		// Mods name projectiles and buffs; vanilla's own code never does.
		if (i.TargetMethod.IsExtern && i.TargetMethod.ContainingType.Name == "ModHooks" && i.TargetMethod.Name == "ProjectileNumbers") _t.NameOf(_t.ProjectileIds, i.Syntax);
		if (i.TargetMethod.IsExtern && i.TargetMethod.ContainingType.Name == "ModHooks" && i.TargetMethod.Name == "EnterTile") _t.NameOf(_t.TileIds, i.Syntax);
		if (i.TargetMethod.IsExtern && i.TargetMethod.ContainingType.Name == "ModHooks" && i.TargetMethod.Name == "EnterWall") _t.NameOf(_t.WallIds, i.Syntax);
		if (i.TargetMethod.IsExtern && i.TargetMethod.ContainingType.Name == "ModHooks" && i.TargetMethod.Name == "PlayerBuff") _t.NameOf(_t.BuffIds, i.Syntax);
		if (i.TargetMethod.IsExtern && i.TargetMethod.ContainingType.Name == "ModHooks") return "crate::mods::" + Translator.Snake(i.TargetMethod.Name) + "(" + string.Join(", ", Args(i.Arguments).Select(a => a.Item2).Prepend("g")) + ")";
		if (name == "System.Text.Encoding.GetBytes" && i.Instance is not IObjectCreationOperation && i.Arguments.Length == 1) return "crate::given::utf8(&" + Expr(i.Arguments[0].Value) + ")";
		if (name == "Terraria.ID.TorchID.TorchColor") return "crate::given::torch_color(g, " + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
		// Things the window holds that only draw.
		if (unused && i.Instance is IOperation wi && Windowed(wi)) return "{\n" + string.Concat(i.Arguments.Select(a => Outside(a.Value))) + "}";
		if (unused && (Facts.Skip.Contains(name) || m.ContainingType.ToDisplayString().StartsWith("Terraria.TimeLogger"))) return "()";
		// The portrait beside a townsperson's words.
		if (m.Name == "TryGetValue" && i.Instance is IFieldReferenceOperation { Field: { Name: "NPCPortraits" } }) return "false";
		if (name is "Terraria.Graphics.Capture.CaptureManager.Scrolling" or "Terraria.GameInput.PlayerInputProfile.UsingDpadMovekeys") return "false";
		if (name is "Terraria.Utils.Width" or "Terraria.Utils.Height" && m.Parameters[0].Type.Name == "Asset") return i.Syntax.ToString().Contains("HairStyleBack") ? m.Name == "Width" ? "534i32" : "198i32" : "32i32";
		if (name is "Terraria.Utils.PressingShift" or "Terraria.Utils.PressingControl") return "g." + (m.Name == "PressingShift" ? "shift" : "control") + "_key.get()";
		if (name == "Terraria.UI.ItemSorting.ItemSortingLayer.Validate") return "crate::given::validate_layer(g, " + Expr(i.Instance) + ", &mut " + Expr(i.Arguments[0].Value).Replace(".clone()", "") + ", &" + Expr(i.Arguments[1].Value) + ")";
		if (name == "Terraria.Localization.LocalizedText.GetValueIfConditionsMet") return "{\nlet (r_, t_) = crate::given::text_if(g, &" + Expr(((IInvocationOperation)Bare(i.Instance)).Arguments[0].Value) + ");\n" + PlaceOf(i.Arguments[0].Value).Text + ".set(t_);\nr_\n}";
		if (name == "Terraria.Utils.Shift") return "crate::given::shift(&" + Expr(i.Arguments[0].Value) + ", " + Expr(i.Arguments[1].Value) + ")";
		if (name == "Terraria.Graphics.FinalFractalHelper.GetFinalFractalProfile") return "crate::effects::fractal(" + Expr(i.Arguments[0].Value) + ")";
		if (m.ContainingType.Name == "SpawnDustMethod" && i.Instance is IFieldReferenceOperation { Instance: { } fp }) return Expr(fp) + ".dust(g, " + string.Join(", ", i.Arguments.Select(a => Expr(a.Value))) + ")";
		if (name == "Microsoft.Xna.Framework.Color.ToVector3") return "(" + Expr(i.Instance) + ").to_vector3()";
		if (name == "Terraria.Achievements.AchievementCondition.Complete" && false) return null;
		if (name == "Terraria.GameContent.UI.Chat.AchievementTagHandler.GenerateTag") return "crate::achievements::tag(&" + Expr(i.Arguments[0].Value) + ")";
		if (name == "Microsoft.Xna.Framework.Rectangle.Union" && m.Parameters.Length == 3) return Expr(i.Arguments[2].Value) + (i.Arguments[2].Value.Syntax.ToString() == i.Arguments[0].Value.Syntax.ToString() ? " = Rectangle::union_into_first(" : " = Rectangle::union_rectangle_rectangle(") + Expr(i.Arguments[0].Value) + ", " + Expr(i.Arguments[1].Value) + ")";
		// What only the player's window shows or knows.
		if (name.EndsWith(".Deactivate") && m.ContainingType.Name == "EffectManager") return unused ? "" : "()";
		if (name == "Terraria.DataStructures.ActiveSections.SectionActivated" || m.MethodKind == MethodKind.DelegateInvoke && i.Instance is IEventReferenceOperation { Event: { Name: "SectionActivated" } }) return "crate::sync::section_activated(g, " + Expr(i.Arguments[0].Value) + ")";
		if (name == "Terraria.Localization.LanguageManager.IndexedFromCategory") return "crate::given::indexed_from(g, " + Expr(i.Arguments[0].Value) + ", " + Expr(i.Arguments[1].Value) + ")";
		if (name == "Terraria.Map.TeleportPylonsMapLayer.IsRevealed") return "crate::given::pylon_revealed(g, " + Expr(i.Arguments[0].Value) + ")";
		if (name == "Terraria.Player.GetCraftingFilterForTile") return "crate::given::crafting_station(g, " + Expr(i.Arguments[0].Value) + ", " + Expr(i.Arguments[1].Value) + ")";
		if (name == "Terraria.Player.InteractWithCraftingStation") return "crate::given::open_crafting(g, " + Expr(i.Arguments[0].Value) + ")";
		if (name == "Terraria.Main.NewTextMultiline") return "crate::sync::new_text_in(g, " + Expr(i.Arguments.First(a => a.Parameter.Ordinal == 0).Value) + ", " + Expr(i.Arguments.First(a => a.Parameter.Ordinal == 2).Value) + ")";
		if (Facts.Play && m.MethodKind == MethodKind.DelegateInvoke && i.Instance is IEventReferenceOperation { Event: { Name: "NetSectionActivated" } }) return "crate::sync::net_section_activated(g, " + string.Join(", ", i.Arguments.Select(a => Expr(a.Value))) + ")";
		if (name == "Terraria.PopupText.NewText") return "crate::effects::popup_" + (m.Parameters[1].Type.Name == "Item" ? "item" : m.Parameters.Length == 2 ? "text" : "npc") + "(g, " + string.Join(", ", i.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => (a.Parameter.Type.Name == "Item" ? "&" : "") + Expr(a.Value))) + ")";
		if (name == "Terraria.PopupText.AssignAsSonarText") return "crate::effects::sonar_text(g, " + Expr(i.Arguments[0].Value) + ")";
		if (name == "Terraria.Graphics.FinalFractalHelper.GetRandomProfileIndex") return "crate::given::fractal_sword(g)";
		if (name == "Terraria.Graphics.Light.ILightingEngine.GetColor") return "crate::given::light(g, " + Expr(i.Arguments[0].Value) + ", " + Expr(i.Arguments[1].Value) + ")";
		if (name == "Microsoft.Xna.Framework.Matrix.CreateRotationZ") return "Turn(" + Expr(i.Arguments[0].Value) + ")";
		if (name == "Microsoft.Xna.Framework.Vector2.Transform" && i.Arguments.Any(a => a.Parameter.Type.Name == "Matrix")) return "{\nlet t_: Turn = " + Expr(i.Arguments.Single(a => a.Parameter.Name == "matrix").Value) + ";\nt_.turn(" + Expr(i.Arguments.Single(a => a.Parameter.Name == "position").Value) + ")\n}";
		if (name == "Terraria.GameContent.Generation.Dungeon.DungeonUtils.IsConsideredDungeonWall") return "crate::given::is_dungeon_wall(g, " + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
		if (name == "Terraria.GameContent.Generation.Dungeon.DungeonUtils.IsConsideredDungeonTile") return "crate::given::is_dungeon_tile(g, " + Expr(i.Arguments[0].Value) + ")";
		if (name == "Terraria.Initializers.DyeInitializer.Load") return "crate::given::load_dyes(g)";
		if (!Facts.Play && name == "Terraria.GameContent.UI.CustomCurrencyManager.Initialize") return "g.custom_currency_id.defender_medals.set(0)";
		if (name == "Terraria.NPC.GiveTownUniqueDataToNPCsThatNeedIt") return "crate::given::town_npc_data(g, " + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
		if (!Facts.Play && name is "Terraria.NetMessage.SendData" or "Terraria.NetMessage.TrySendData" && !Facts.Play)
		{
			var a = Args(i.Arguments);
			if (a.Zip(a.Skip(1)).Any(z => z.First.Item1.Ordinal > z.Second.Item1.Ordinal)) throw No(i, "a message with its arguments in another order");
			return (unused ? "" : "{ ") + "crate::sync::send_data(g, " + string.Join(", ", a.Select(x => x.Item2)) + ")" + (unused ? "" : "; true }");
		}
		if (name is "Terraria.Item.Clone" or "Terraria.Item.DeepClone") return Receiver(i.Instance) + ".copy()";
		// What an item is, and its prefix: the native versions.
		if (name is "Terraria.Item.SetDefaults" or "Terraria.Item.Prefix") return "crate::given::item_" + _t.MethodName(m) + "(g, " + string.Join(", ", Args(i.Arguments).Select(a => a.Item2).Prepend(i.Instance is IInstanceReferenceOperation ? "this" : "&" + Receiver(i.Instance))) + ")";
		if (m.ContainingType is { IsGenericType: true, Name: "TileEntityType" } tt && m.IsStatic)
		{
			string id = "crate::given::entity_id::" + _t.Module((INamedTypeSymbol)tt.TypeArguments[0]).ToUpperInvariant(), at = string.Join(", ", i.Arguments.Select(a => Expr(a.Value)));
			if (m.Name == "Find") return "crate::given::find_tile_entity(g, " + at + ", " + _t.Test((INamedTypeSymbol)tt.TypeArguments[0]) + ")";
			var real = _t.TileEntityMethod(m.Name);
			return _t.Method(real, i.Syntax) + "(g, " + at + ", " + id + ")";
		}
		if (m.Name is "TryGetAt" or "TryGet" && m.IsGenericMethod && m.ContainingType.ToDisplayString() == "Terraria.DataStructures.TileEntity")
			return "crate::given::tile_entity_" + (m.Name == "TryGet" ? "by_id" : "at") + "(g, " + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ", " + _t.Test((INamedTypeSymbol)m.TypeArguments[0]) + ")";
		if (!m.IsStatic && Facts.IsCut(m.ContainingType) && Facts.IsCut(m.ReturnType) && !m.ReturnsVoid) { string oe = Outside(i); return oe == "" ? "Cut" : "{\n" + oe + "Cut\n}"; }
		if (!m.IsStatic || !Facts.IsCutMember(m)) return null;
		string value = name switch { _ => m.ReturnType.ToDisplayString() == "ReLogic.Utilities.SlotId" ? "SlotId::INVALID" : unused || Facts.IsCut(m.ReturnType) ? "" : null };
		if (value == null || i.Arguments.Any(a => a.Parameter.RefKind is RefKind.Ref or RefKind.Out)) return null;
		string pre = "", list = "";
		foreach (var a in i.Arguments)
		{
			string prim = Translator_Prim(a.Parameter.Type);
			if (prim == null && a.Parameter.Type.ToDisplayString() == "Microsoft.Xna.Framework.Vector2") { int n = ++_n; pre += "let n" + n + "_: Vector2 = " + Expr(a.Value) + ";\n"; list += "n" + n + "_.x as f64, n" + n + "_.y as f64, "; }
			else if (prim == null) pre += Outside(a.Value);
			else { int n = ++_n; pre += "let n" + n + "_: " + prim + " = " + Expr(a.Value) + ";\n"; list += "n" + n + "_" + (prim == "bool" ? " as u8" : "") + " as f64, "; }
		}
		return "{\n" + pre + "crate::given::note(g, \"" + name.Replace("Terraria.", "") + "\", &[" + list.TrimEnd(',', ' ') + "]);\n" + (value != "" ? value + "\n" : Facts.IsCut(m.ReturnType) && !m.ReturnsVoid ? "Cut\n" : "") + "}";
	}

	string SwitchValue(ISwitchExpressionOperation s)
	{
		string b = "(match " + Expr(s.Value) + " {\n"; bool all = false;
		foreach (var a in s.Arms)
		{
			string pat = Pattern(a.Pattern, s.Value.Type);
			b += pat + (a.Guard == null ? "" : " if " + Expr(a.Guard)) + " => " + (a.Value.Syntax is ThrowExpressionSyntax { Expression: ObjectCreationExpressionSyntax thrown } ? "throw(\"" + thrown.Type + "\")" : Expr(a.Value)) + ",\n";
			all |= pat == "_" && a.Guard == null;
		}
		return b + (all ? "" : "_ => throw(\"SwitchExpressionException\"),\n") + "})";
	}

	string Pattern(IPatternOperation p, ITypeSymbol type)
	{
		switch (p)
		{
			case IDiscardPatternOperation: return "_";
			case IConstantPatternOperation c when c.Value.ConstantValue.HasValue && c.Value.ConstantValue.Value != null && Translator_Prim(type) is string t && t[0] != 'f': return Literal(c.Value.ConstantValue.Value, type, p).Trim('(', ')');
			case IBinaryPatternOperation b when b.OperatorKind == BinaryOperatorKind.Or: return Pattern(b.LeftPattern, type) + " | " + Pattern(b.RightPattern, type);
			case IRelationalPatternOperation r when Translator_Prim(type) is string t && t[0] != 'f':
				string v = Literal(r.Value.ConstantValue.Value, type, p).Trim('(', ')');
				return r.OperatorKind switch { BinaryOperatorKind.LessThan => ".." + v, BinaryOperatorKind.LessThanOrEqual => "..=" + v, BinaryOperatorKind.GreaterThanOrEqual => v + "..", _ => throw No(p, "a > pattern") };
		}
		throw No(p, "a pattern");
	}

	/// `CreativePowerManager.Register<T>`. `PowerTypeStorage<T>.Power` is the object of that class in the manager's table (`given::power`).
	string Power(IInvocationOperation i)
	{
		var of = (INamedTypeSymbol)i.TargetMethod.TypeArguments[0]; var made = of.InstanceConstructors.Single(c => c.Parameters.Length == 0);
		var power = Translator.Root(of);
		string set(string p, string v) => _t.Virtual(power.GetMembers(p).OfType<IPropertySymbol>().Single().SetMethod, i.Syntax) + "(g, &p_, " + v + ");\n";
		string all = Convert.ToString(((INamedTypeSymbol)power.GetMembers("DefaultPermissionLevel").OfType<IPropertySymbol>().Single().Type).GetMembers("CanBeChangedByEveryone").OfType<IFieldSymbol>().Single().ConstantValue);
		string make = made.IsImplicitlyDeclared ? _t.Fresh(of, i.Syntax) : _t.Method(made, i.Syntax) + "(g)", bi = made.IsImplicitlyDeclared ? _t.BaseInit(of, "&p_", i.Syntax) : "";
		return "{\nlet m_ = " + Receiver(i.Instance) + ";\nlet p_ = " + make + ";\n" + bi + set("DefaultPermissionLevel", all) + set("CurrentPermissionLevel", all) + "let n_ = m_.powers_count.get();\nlet s_ = " + Expr(i.Arguments[0].Value) + ";\nm_.powers_by_id.get().set(n_, p_.clone());\nm_.powers_by_name.get().set(s_.clone(), p_.clone());\n"
			+ set("PowerId", "n_") + set("ServerConfigName", "s_.clone()") + "m_.powers_count.set(n_ + 1);\n}";
	}

	string IsPattern(IIsPatternOperation i)
	{
		var p = i.Pattern; string not = "";
		if (p is INegatedPatternOperation n) { p = n.Pattern; not = "!"; }
		// The sky of the credits is always there in vanilla's client; only its length is asked.
		if (Facts.Play && p is IDeclarationPatternOperation { MatchedType: { Name: "CreditsRollSky" } }) return not + "true";
		if (Facts.Play && p is IDeclarationPatternOperation or IRecursivePatternOperation)
		{
			string pn = "p" + ++_n + "_";
			return not + "{\nlet " + pn + " = " + Expr(i.Value) + ";\n" + Matches(p, pn, i.Value.Type, i) + "\n}";
		}
		if (p is IConstantPatternOperation c && c.Value.ConstantValue.HasValue && c.Value.ConstantValue.Value == null) return not + Receiver(i.Value) + ".is_null()";
		return not + "matches!(" + Expr(i.Value) + ", " + Pattern(p, i.Value.Type) + ")";
	}

	/// Whether the value in the Rust variable `v` fits a pattern; what the pattern declares is set on the way.
	string Matches(IPatternOperation p, string v, ITypeSymbol from, IOperation at)
	{
		string Bind(ISymbol s, string value)
		{
			if (s is not ILocalSymbol l) return "";
			if (_shared.Contains(l)) throw No(at, "a pattern variable that a lambda changes");
			string text = "let mut " + Translator.VarName(l) + ": " + _t.Type(l.Type, at.Syntax) + " = Default::default();\n";
			if (!_hoist.Contains(text)) _hoist.Add(text);
			return " && {\n" + Translator.VarName(l) + " = " + value + ";\ntrue\n}";
		}
		switch (p)
		{
			case IDiscardPatternOperation: return "true";
			case INegatedPatternOperation n: return "!(" + Matches(n.Pattern, v, from, at) + ")";
			case IConstantPatternOperation c when IsNull(c.Value): return v + ".is_null()";
			case IConstantPatternOperation or IRelationalPatternOperation or IBinaryPatternOperation: return "matches!(" + v + ", " + Pattern(p, from) + ")";
			case IDeclarationPatternOperation { MatchesNull: true } d: return "true" + Bind(d.DeclaredSymbol, v + ".clone()");
			case IDeclarationPatternOperation or IRecursivePatternOperation:
				var rp = p as IRecursivePatternOperation; var to = rp?.MatchedType ?? ((IDeclarationPatternOperation)p).MatchedType;
				if (rp != null && rp.DeconstructionSubpatterns.Length > 0) throw No(at, "a pattern");
				string r, inner = v;
				if (to.IsValueType && Facts.IsAny(from)) { inner = v + "x"; r = "{\nlet " + inner + ": " + _t.Type(to, at.Syntax) + " = " + v + ".value();\n" + v + ".is::<" + _t.Type(to, at.Syntax) + ">()"; }
				else if (to.IsValueType)
				{
					if (from.IsValueType && !SymbolEqualityComparer.Default.Equals(from, to)) throw No(at, "a pattern on a nullable value");
					if (!from.IsValueType) throw No(at, "a pattern");
					r = "true";
				}
				else if ((Translator.AnyEntity(from) || Facts.IsAny(from)) && Translator.EntityKind(to) is string kind) { inner = v + "x"; r = "{\nlet " + inner + " = " + v + ".as_" + kind + "();\n!" + inner + ".is_null()"; }
				else if (Translator.AnyEntity(from) && Translator.AnyEntity(to) || Translator.EntityKind(from) != null && SymbolEqualityComparer.Default.Equals(from, to)) r = "!" + v + ".is_null()";
				else if (from is INamedTypeSymbol f && to is INamedTypeSymbol t)
				{
					bool up = Translator.Is(f, t);
					if (!up && !Translator.Is(t, f)) throw No(at, "a pattern");
					r = up ? "!" + v + ".is_null()" : _t.Test(t) + "(&" + v + ")";
				}
				else throw No(at, "a pattern");
				if (rp != null) foreach (var s in rp.PropertySubpatterns)
				{
					if (s.Member is not IMemberReferenceOperation { Member: var sm } sr) throw No(at, "a pattern");
					string part = "p" + ++_n + "_", read = sm is IPropertySymbol sp && !Translator.IsAuto(sp) ? _t.Method(sp.GetMethod, at.Syntax) + "(g, &" + inner + ")" : inner + "." + _t.InstanceField(sm, sr.Type, at.Syntax) + (to.IsValueType ? ".clone()" : ".get()");
					r += " && {\nlet " + part + " = " + read + ";\n" + Matches(s.Pattern, part, sr.Type, at) + "\n}";
				}
				return r + Bind(rp?.DeclaredSymbol ?? (p as IDeclarationPatternOperation)?.DeclaredSymbol, inner + ".clone()") + (inner != v ? "\n}" : "");
		}
		throw No(at, "a pattern");
	}

	string Coalesce(ICoalesceOperation c)
	{
		if (c.Value.Type.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T)
			return c.Type.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T ? "(match " + Expr(c.Value) + " { None => " + Expr(c.WhenNull) + ", c_ => c_ })" : "(match " + Expr(c.Value) + " { Some(c_) => c_, None => " + Expr(c.WhenNull) + " })";
		return "{\nlet c_ = " + Expr(c.Value) + ";\nif c_.is_null() { " + Expr(c.WhenNull) + " } else { c_ }\n}";
	}

	string Access(IConditionalAccessOperation c)
	{
		if (c.Operation.Type.ToDisplayString() == "Terraria.WorldBuilding.GenerationProgress") return Expr(c.WhenNotNull);
		if (Facts.Play && Playing(c.Operation.Type) && c.Type.SpecialType == SpecialType.System_Void) return "{\n" + Outside(c.Operation) + "}";
		if (c.Operation.Type.IsValueType) throw No(c, "?. on a nullable value");
		string n = "a" + ++_n + "_";
		string of = Expr(c.Operation);
		_access.Push(n);
		string v = Expr(c.WhenNotNull);
		_access.Pop();
		if (c.Type.SpecialType == SpecialType.System_Void) return "{\nlet " + n + " = " + of + ";\nif !" + n + ".is_null() { " + v + "; }\n}";
		bool wrap = c.Type.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T && c.WhenNotNull.Type.OriginalDefinition.SpecialType != SpecialType.System_Nullable_T;
		return "{\nlet " + n + " = " + of + ";\nif " + n + ".is_null() { Default::default() } else { " + (wrap ? "Some(" + v + ")" : v) + " }\n}";
	}

	string Delegate(IDelegateCreationOperation d)
	{
		static string lmn(IMethodSymbol m) => m.ContainingType.ToDisplayString() + "." + m.Name;
		if (d.Target is IAnonymousFunctionOperation f) return Lambda(f, (INamedTypeSymbol)d.Type);
		if (d.Target is IMethodReferenceOperation { Method: { IsStatic: true } lm } && Facts.Play && Translator.Later(lm)) return "Fun::Cut(\"" + lm.ContainingType.Name + "." + lm.Name + "\")";
		if (d.Target is IMethodReferenceOperation m && m.Method.IsStatic) { string path = _t.Method(m.Method, d.Syntax); if (Facts.Play && d.Type.Name is "HookFormat" or "GetStyleMethod" or "IsTileFitForTreeGroundTest" or "IsWallTypeFitForTreeBack" or "GroundValidTest" || Facts.Play && (lmn(m.Method) == "Terraria.GetItemSettings.MakeNewAndShiny" || lmn(m.Method).StartsWith("Terraria.DelegateMethods.M") || lmn(m.Method).StartsWith("Terraria.Mount.Meowcart") || lmn(m.Method).StartsWith("Terraria.DataStructures.ArmorSetBonuses."))) _t.HookMethods[m.Method.ContainingType.Name + "." + m.Method.Name] = (_t.Type(d.Type, d.Syntax), path); return "Fun::Method(\"" + path + "\", Rc::new(" + path + "))"; }
		// A method of this object, or of a set: the object is kept, as in C#.
		if (d.Target is IMethodReferenceOperation { Instance: { } on } mi && !mi.IsVirtual)
		{
			var ps = mi.Method.Parameters;
			if (ps.Any(p => p.RefKind != RefKind.None)) throw No(d, "a delegate with ref parameters");
			string self = on is IInstanceReferenceOperation ? "this.clone()" : ListOf(on, false) + (PlaceOf(on) is Place { Var: true } ? "" : ".clone()");
			string call = Kind(mi.Method.ContainingType) == "Set" && mi.Method.Name == "Contains" ? "self_.contains(&p0_)" : Kind(mi.Method.ContainingType) == null ? _t.Method(mi.Method, d.Syntax) + "(g, &self_" + string.Concat(ps.Select((p, k) => ", p" + k + "_")) + ")" : throw No(d, "a delegate of a collection's method");
			return "{\nlet self_ = " + self + ";\nFun::Known(Rc::new(move |" + string.Join(", ", ps.Select((p, k) => "p" + k + "_: " + _t.Type(p.Type, d.Syntax)).Prepend("g: &Gen")).Replace("'a", "'_") + "| " + call + "))\n}";
		}
		throw No(d, "a delegate that is not a static method");
	}

	/// A lambda is a closure that owns what it captures. A captured variable that changes is a shared `Rc<Var>` (see `Capture`), as in C#.
	string Lambda(IAnonymousFunctionOperation f, INamedTypeSymbol type)
	{
		string pre = "";
		var own = new HashSet<ISymbol>(f.Body.Descendants().OfType<IVariableDeclaratorOperation>().Select(v => (ISymbol)v.Symbol).Concat(f.Symbol.Parameters).Concat(f.Body.Descendants().OfType<IAnonymousFunctionOperation>().SelectMany(a => a.Symbol.Parameters)), SymbolEqualityComparer.Default);
		foreach (var u in f.Body.Descendants().Select(o => o is ILocalReferenceOperation l ? (l.Local, l.Type) : o is IParameterReferenceOperation p ? (p.Parameter, p.Type) : ((ISymbol)null, (ITypeSymbol)null)).Where(u => u.Item1 != null && own.Add(u.Item1)))
		{
			if (Translator.IsSourceTile(u.Item2)) throw No(f, "a lambda that captures a tile");
			string n = Translator.Snake(u.Item1.Name);
			pre += "let " + n + " = " + n + ".clone();\n";
		}
		bool self = f.Body.Descendants().Any(o => o is IInstanceReferenceOperation { ReferenceKind: InstanceReferenceKind.ContainingTypeInstance });
		if (self) pre += "let self_ = this.clone();\n";
		var ps = f.Symbol.Parameters.Where(p => !Translator.Dropped(p.Type)).Select((p, k) => (p.RefKind == RefKind.None ? "mut " : "") + (p.Name.Trim('_') == "" || p.Name[0] == '<' ? "p" + k + "_" : Translator.VarName(p)) + ": " + (p.RefKind == RefKind.None ? "" : "&mut ") + _t.Type(p.Type, f.Syntax));
		var ret = _ret;
		var jumps = new Dictionary<ILabelSymbol, (string jump, string label)>(_jumps, SymbolEqualityComparer.Default);
		_jumps.Clear();
		_ret = v => v != null ? "return " + v : "return";
		string b = Block(f.Body);
		_ret = ret;
		_jumps.Clear();
		foreach (var j in jumps) _jumps[j.Key] = j.Value;
		return "{\n" + pre + "Fun::Known(Rc::new(move |" + string.Join(", ", ps.Prepend("g: &Gen")).Replace("'a", "'_") + "| " + (f.Symbol.ReturnsVoid ? "" : "-> " + _t.Type(f.Symbol.ReturnType, f.Syntax) + " ") + "{\n" + (self ? "let this = &self_;\n" : "") + b.Substring(2).Replace("<'a>", "<'_>") + "))\n}";
	}

	/// Variables of the body that a lambda captures and that change somewhere: they live in an `Rc<Var>`.
	readonly HashSet<ISymbol> _shared = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
	string Capture(IBlockOperation b)
	{
		var all = b.Descendants().ToList();
		var captured = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
		foreach (var f in all.OfType<IAnonymousFunctionOperation>())
		{
			var own = new HashSet<ISymbol>(f.Body.Descendants().OfType<IVariableDeclaratorOperation>().Select(v => (ISymbol)v.Symbol).Concat(f.Symbol.Parameters).Concat(f.Body.Descendants().OfType<IAnonymousFunctionOperation>().SelectMany(a => a.Symbol.Parameters)), SymbolEqualityComparer.Default);
			foreach (var o in f.Body.Descendants()) if (Variable(o) is ISymbol v && !own.Contains(v)) captured.Add(v);
		}
		if (captured.Count == 0) return "";
		foreach (var o in all)
		{
			var t = o is IAssignmentOperation a ? a.Target : o is IIncrementOrDecrementOperation i ? i.Target : o is IArgumentOperation { Parameter: { RefKind: not RefKind.None } } g ? g.Value : null;
			while (t is IFieldReferenceOperation { Instance: { } inst } && inst.Type.IsValueType) t = inst;
			if (t is IDeclarationExpressionOperation d) t = d.Expression;
			if (t != null && Variable(t) is ISymbol v && captured.Contains(v)) _shared.Add(v);
		}
		foreach (var v in all.OfType<IVariableDeclaratorOperation>()) if (captured.Contains(v.Symbol) && v.Initializer == null && !(v.Parent is IForEachLoopOperation)) _shared.Add(v.Symbol);
		return string.Concat(_shared.OfType<IParameterSymbol>().Where(p => _m != null && _m.Parameters.Contains(p, SymbolEqualityComparer.Default)).Select(p => p.RefKind == RefKind.None ? "let " + Translator.VarName(p) + " = Rc::new(Var::new(" + Translator.VarName(p) + "));\n" : throw No(b, "a lambda that captures a ref parameter")));
	}
	static ISymbol Variable(IOperation o) => o is ILocalReferenceOperation l ? l.Local : o is IParameterReferenceOperation p ? p.Parameter : null;

	/// "List", "Set" or "Map" for .NET's collections.
	static string Kind(ITypeSymbol t) => t is INamedTypeSymbol n && n.IsGenericType ? n.OriginalDefinition.ToDisplayString() switch { "System.Collections.Generic.List<T>" or "System.Collections.ObjectModel.ReadOnlyCollection<T>" or "System.Collections.Generic.ICollection<T>" => "List", "System.Collections.Generic.HashSet<T>" => "Set", "System.Collections.Generic.Queue<T>" => "Queue", "Terraria.DataStructures.DoubleStack<T1>" => "Stack", "System.Collections.Generic.Dictionary<TKey, TValue>" => "Map", "System.Collections.Concurrent.ConcurrentDictionary<TKey, TValue>" when Facts.Play => "Map", _ => null } : null;

	static bool IsListType(ITypeSymbol t) => t is INamedTypeSymbol n && n.IsGenericType && n.OriginalDefinition.ToDisplayString() is "System.Collections.Generic.List<T>" or "System.Collections.ObjectModel.ReadOnlyCollection<T>" or "System.Collections.Generic.ICollection<T>";

	string Property(IPropertyReferenceOperation p)
	{
		if (Facts.Play && p.Property.ContainingType.Name == "ArraySegment" && p.Property.Name is "Array" or "Offset" or "Count") return "(" + Expr(p.Instance) + ")." + Translator.Snake(p.Property.Name);
		if (Translator.IsAuto(p.Property)) return Load(PlaceOf(p));
		if (Kind(p.Property.ContainingType) is "Set" or "Map" or "Queue" or "Stack")
		{
			if (p.Property.Name == "Count") return ArrayOf(p.Instance, true) + ".count()";
			if (p.Property.Name == "Keys") return ArrayOf(p.Instance, true) + ".to_list().select(|x_| x_.key)";
			if (p.Property.IsIndexer) return ArrayOf(p.Instance, false) + ".get(&" + Expr(p.Arguments[0].Value) + ")";
		}
		if (p.Instance?.Type is IArrayTypeSymbol at && p.Property.Name == "Length") return ArrayOf(p.Instance, true) + ".len()";
		if (IsListType(p.Property.ContainingType))
		{
			if (p.Property.Name == "Count") return ListOf(p.Instance, true) + ".count()";
			if (p.Property.IsIndexer) return ListOf(p.Instance, Pure(p.Arguments[0].Value)) + ".get(" + Expr(p.Arguments[0].Value) + ")";
		}
		if (p.Property.ContainingType.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T)
			return p.Property.Name == "HasValue" ? Expr(p.Instance) + ".is_some()" : Expr(p.Instance) + ".expect(\"InvalidOperationException\")";
		if (Facts.Play && p.Property.ContainingType.SpecialType == SpecialType.System_String && p.Property.IsIndexer) return "crate::given::char_at(&" + Expr(p.Instance) + ", " + Expr(p.Arguments[0].Value) + ")";
		if (Facts.Play && p.Property.ContainingType.SpecialType == SpecialType.System_String && p.Property.Name == "Length") return "crate::given::length(&" + Expr(p.Instance) + ")";
		if (Facts.Play && p.Property.ContainingType.ToDisplayString() == "System.TimeSpan" && p.Property.Name == "TotalSeconds") return "(" + Expr(p.Instance) + ".ticks as f64 / 10000000.0)";
		if (p.Property.DeclaringSyntaxReferences.Length == 0 && p.Property.ContainingType.IsValueType && Extern(p.Property.ContainingType) is string x)
			return p.Property.IsStatic ? x + "::" + Translator.Snake(p.Property.Name) + "()" : Expr(p.Instance) + "." + Translator.Snake(p.Property.Name) + "()";
		if (p.Property.DeclaringSyntaxReferences.Length == 0 || p.Property.GetMethod == null) throw No(p, "the property " + p.Property.ToDisplayString());
		if (p.Property.IsIndexer) return Call(p.Property.GetMethod, p.Instance, p.Arguments.Select(x => ((IParameterSymbol)p.Property.GetMethod.Parameters[x.Parameter.Ordinal], Expr(x.Value), Pure(x.Value))).ToList(), p);
		return Call(p.Property.GetMethod, p.Instance, new List<(IParameterSymbol, string, bool)>(), p);
	}

	static string Extern(ITypeSymbol t) => t.ToDisplayString() switch { "ReLogic.Utilities.Vector2D" => "Vector2D", "Microsoft.Xna.Framework.Rectangle" => "Rectangle", "Microsoft.Xna.Framework.Point" => "Point", "Microsoft.Xna.Framework.Vector2" => "Vector2", "Microsoft.Xna.Framework.Vector4" => "Vector4", "Microsoft.Xna.Framework.Color" when Facts.Play => "Color", "Microsoft.Xna.Framework.Vector3" when Facts.Play => "Vector3", _ => null };

	string Unary(IUnaryOperation u)
	{
		if (u.OperatorMethod != null) return Call(u.OperatorMethod, null, new List<(IParameterSymbol, string, bool)> { (u.OperatorMethod.Parameters[0], Expr(u.Operand), true) }, u);
		if (u.IsLifted) throw No(u);
		switch (u.OperatorKind)
		{
			case UnaryOperatorKind.Not: return "!" + Expr(u.Operand);
			case UnaryOperatorKind.BitwiseNegation: return "!" + Expr(u.Operand);
			case UnaryOperatorKind.Plus: return Expr(u.Operand);
			case UnaryOperatorKind.Minus: return "(-" + Expr(u.Operand) + ")";
		}
		throw No(u);
	}

	static bool IsNull(IOperation op) { while (op is IConversionOperation c) op = c.Operand; return op is ILiteralOperation l && l.ConstantValue.HasValue && l.ConstantValue.Value == null; }

	string BinaryOp(IBinaryOperation b)
	{
		if (Facts.Play && b.OperatorKind == BinaryOperatorKind.Add && b.Type?.SpecialType == SpecialType.System_String)
			return "crate::given::join(&[" + string.Join(", ", new[] { b.LeftOperand, b.RightOperand }.Select(o => o is IConversionOperation { Type: { SpecialType: SpecialType.System_Object } } c ? c.Operand : o).Select(o =>
				o.Type?.SpecialType == SpecialType.System_String ? "&" + Expr(o) : o.Type?.SpecialType == SpecialType.System_Char ? "&crate::given::letter(" + Expr(o) + ")" : Translator_Prim(o.Type) is "i32" or "u8" or "i16" or "u16" or "i64" or "u32" && o.Type.SpecialType != SpecialType.System_Char && o.Type.TypeKind != TypeKind.Enum ? "&Str::new(&(" + Expr(o) + ").to_string())" : throw No(b, "a sum of strings"))) + "])";
		// ILSpy writes the instruction `neg` of a float as `0 - x`. They differ for x = 0: the negation is -0. (The original has three real `0 - x`, where it makes no difference.)
		if (b.OperatorKind == BinaryOperatorKind.Subtract && b.OperatorMethod == null && b.LeftOperand.ConstantValue is { HasValue: true, Value: 0f or 0.0 } && Translator_Prim(b.Type) is "f32" or "f64") return "(-" + Expr(b.RightOperand) + ")";
		// With a null on either side a comparison is false.
		if (b.IsLifted && !IsNull(b.LeftOperand) && !IsNull(b.RightOperand) && b.OperatorMethod == null && b.OperatorKind is BinaryOperatorKind.LessThan or BinaryOperatorKind.LessThanOrEqual or BinaryOperatorKind.GreaterThan or BinaryOperatorKind.GreaterThanOrEqual)
			return "matches!((" + Expr(b.LeftOperand) + ", " + Expr(b.RightOperand) + "), (Some(l_), Some(r_)) if " + Binary(b.OperatorKind, "l_", "r_", null, b) + ")";
		if (Facts.Play && b.IsLifted && b.OperatorMethod == null && b.OperatorKind is BinaryOperatorKind.Add or BinaryOperatorKind.Subtract or BinaryOperatorKind.Multiply or BinaryOperatorKind.Divide && b.Type is INamedTypeSymbol { TypeArguments: { Length: 1 } nta })
			return "(match (" + Expr(b.LeftOperand) + ", " + Expr(b.RightOperand) + ") { (Some(l_), Some(r_)) => Some(" + Binary(b.OperatorKind, "l_", "r_", Translator_Prim(nta[0]), b) + "), _ => None })";
		if (Facts.Play && b.IsLifted && b.OperatorMethod == null && b.OperatorKind is BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals && !IsNull(b.LeftOperand) && !IsNull(b.RightOperand)) return "(" + Expr(b.LeftOperand) + (b.OperatorKind == BinaryOperatorKind.Equals ? " == " : " != ") + Expr(b.RightOperand) + ")";
		if (b.IsLifted && !IsNull(b.LeftOperand) && !IsNull(b.RightOperand)) throw No(b, "an operator on nullable values");
		if (Facts.Play && b.OperatorKind is BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals && IsNull(b.RightOperand) && Strip(b.LeftOperand) is IEventReferenceOperation { Event: { IsStatic: true } nev }) return _t.Subscribers(nev, b.Syntax).Count > 0 == (b.OperatorKind == BinaryOperatorKind.NotEquals) ? "true" : "false";
		bool eq = b.OperatorKind == BinaryOperatorKind.Equals, ne = b.OperatorKind == BinaryOperatorKind.NotEquals;
		if ((eq || ne) && Facts.Play && IsNull(b.RightOperand) && Bare(b.LeftOperand).Type?.Name == "RecipeFilter") return (ne ? "!" : "") + Expr(Bare(b.LeftOperand)) + ".is_null()";
		if ((eq || ne) && (Facts.Play ? !IsNull(b.LeftOperand) && Facts.IsCut(Bare(b.LeftOperand).Type) || !IsNull(b.RightOperand) && Facts.IsCut(Bare(b.RightOperand).Type) : Facts.IsCut(b.LeftOperand.Type) || Facts.IsCut(b.RightOperand.Type))) return "cut::<bool>(\"" + Name(b) + "\")";
		if (b.OperatorKind is BinaryOperatorKind.ConditionalAnd or BinaryOperatorKind.ConditionalOr)
		{
			bool skip = b.OperatorKind == BinaryOperatorKind.ConditionalAnd;
			if (Known(b.LeftOperand) == skip) return Expr(b.RightOperand);
			if (Known(b.RightOperand) == skip) return Expr(b.LeftOperand);
			// What cannot be translated is a stop only for those who get as far as the right side.
			if (Facts.Play)
			{
				string left = Expr(b.LeftOperand), right; int hoisted = _hoist.Count, open = _access.Count;
				try { right = Expr(b.RightOperand); }
				catch (Unsupported e)
				{
					while (_access.Count > open) _access.Pop();
					_hoist.RemoveRange(hoisted, _hoist.Count - hoisted);
					if (b.RightOperand.Descendants().Any(o => o is IDeclarationExpressionOperation)) throw;
					_t.Stops[(_m == null ? "?" : Translator.PlayName(_m)) + " " + (b.RightOperand.Syntax.GetLocation().GetLineSpan().StartLinePosition.Line + 1)] = e.Message;
					right = "cut::<bool>(" + SymbolDisplay.FormatLiteral("not translated: " + e.Message, true) + ")";
				}
				return Binary(b.OperatorKind, left, right, "bool", b);
			}
		}
		if ((eq || ne) && (IsNull(b.RightOperand) || IsNull(b.LeftOperand)))
		{
			var side = Strip(IsNull(b.RightOperand) ? b.LeftOperand : b.RightOperand);
			if (side.Type?.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T) return Expr(side) + (eq ? ".is_none()" : ".is_some()");
		}
		if ((eq || ne) && (IsNull(b.RightOperand) || IsNull(b.LeftOperand))) return (ne ? "!" : "") + Receiver(Strip(IsNull(b.RightOperand) ? b.LeftOperand : b.RightOperand)) + ".is_null()";
		if (b.OperatorMethod != null && b.OperatorMethod.ContainingType.SpecialType != SpecialType.System_String)
			return Call(b.OperatorMethod, null, new List<(IParameterSymbol, string, bool)> { (b.OperatorMethod.Parameters[0], Expr(b.LeftOperand), Pure(b.LeftOperand)), (b.OperatorMethod.Parameters[1], Expr(b.RightOperand), Pure(b.RightOperand)) }, b);
		var lt = b.LeftOperand.Type;
		if ((eq || ne) && Translator.EntityKind(Strip(b.LeftOperand).Type) != null && Translator.AnyEntity(Strip(b.RightOperand).Type)) return "(" + Expr(Strip(b.RightOperand)) + (eq ? " == " : " != ") + "Entity::from(" + Expr(Strip(b.LeftOperand)) + "))";
		if ((eq || ne) && Translator.AnyEntity(Strip(b.LeftOperand).Type) && Translator.EntityKind(Strip(b.RightOperand).Type) != null) return "(" + Expr(Strip(b.LeftOperand)) + (eq ? " == " : " != ") + "Entity::from(" + Expr(Strip(b.RightOperand)) + "))";
		if ((eq || ne) && lt.IsReferenceType && lt.SpecialType != SpecialType.System_String) return (ne ? "!" : "") + Receiver(Strip(b.LeftOperand)) + ".same(&" + Expr(Strip(b.RightOperand)) + ")";
		if ((eq || ne) && lt.SpecialType == SpecialType.System_String) return "(" + Expr(b.LeftOperand) + (eq ? " == " : " != ") + Expr(b.RightOperand) + ")";
		return Binary(b.OperatorKind, Expr(b.LeftOperand), Expr(b.RightOperand), Translator_Prim(lt) ?? throw No(b, "an operator on " + lt.ToDisplayString()), b);
	}
	static IOperation Unboxed(IOperation op) => op is IConversionOperation { IsImplicit: true } c ? c.Operand : op;
	static IOperation Strip(IOperation op) { while (op is IConversionOperation c && c.IsImplicit && c.Operand.Type != null && c.Operand.Type.IsReferenceType) op = c.Operand; return op; }

	string Binary(BinaryOperatorKind k, string l, string r, string ty, IOperation at)
	{
		switch (k)
		{
			case BinaryOperatorKind.LeftShift: return $"{l}.wrapping_shl({r} as u32)";
			case BinaryOperatorKind.RightShift: return $"{l}.wrapping_shr({r} as u32)";
		}
		string o = k switch
		{
			BinaryOperatorKind.Add => "+", BinaryOperatorKind.Subtract => "-", BinaryOperatorKind.Multiply => "*", BinaryOperatorKind.Divide => "/", BinaryOperatorKind.Remainder => "%",
			BinaryOperatorKind.And => "&", BinaryOperatorKind.Or => "|", BinaryOperatorKind.ExclusiveOr => "^", BinaryOperatorKind.ConditionalAnd => "&&", BinaryOperatorKind.ConditionalOr => "||",
			BinaryOperatorKind.Equals => "==", BinaryOperatorKind.NotEquals => "!=", BinaryOperatorKind.LessThan => "<", BinaryOperatorKind.LessThanOrEqual => "<=", BinaryOperatorKind.GreaterThan => ">", BinaryOperatorKind.GreaterThanOrEqual => ">=",
			_ => throw No(at, "the operator " + k),
		};
		return $"({l} {o} {r})";
	}

	string Cast(string e, string from, string to, IOperation at)
	{
		if (from == to) return e;
		if (from == "bool" || to == "bool") throw No(at, "a conversion of a bool");
		if (from[0] == 'f' && to[0] != 'f')
		{
			string s = from == "f32" ? "(" + e + " as f64)" : e;
			// As Mono's x86-64 code does it: 32-bit conversion for int and smaller types, 64-bit for uint and long.
			if (to == "i32") return "i32_f64(" + s + ")";
			if (to is "u8" or "i8" or "u16" or "i16") return "(i32_f64(" + s + ") as " + to + ")";
			if (to == "i64") return "i64_f64(" + s + ")";
			if (to == "u32") return "(i64_f64(" + s + ") as u32)";
			throw No(at, "a conversion from " + from + " to " + to);
		}
		return "(" + e + " as " + to + ")";
	}

	string Convert_(IConversionOperation c)
	{
		if (c.OperatorMethod != null) return Call(c.OperatorMethod, null, new List<(IParameterSymbol, string, bool)> { (c.OperatorMethod.Parameters[0], Expr(c.Operand), true) }, c);
		if (c.IsChecked) throw No(c, "a checked conversion");
		if (Facts.Play && c.Operand is IInvocationOperation { TargetMethod: { Name: "CreateInstance", ContainingType: { Name: "Activator" } } }) return Expr(c.Operand);
		var from = c.Operand.Type; var to = c.Type;
		if (from == null) return "Default::default()";
		if (SymbolEqualityComparer.Default.Equals(from, to)) return Expr(c.Operand);
		if (to.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T && SymbolEqualityComparer.Default.Equals(((INamedTypeSymbol)to).TypeArguments[0], from)) return "Some(" + Expr(c.Operand) + ")";
		if (IsNull(c.Operand)) return "Default::default()";
		if (to.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T && Translator_Prim(((INamedTypeSymbol)to).TypeArguments[0]) is string tn)
		{
			if (Translator_Prim(from) is string fn) return "Some(" + Cast(Expr(c.Operand), fn, tn, c) + ")";
			if (from.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T && Translator_Prim(((INamedTypeSymbol)from).TypeArguments[0]) is string fnn) return "(" + Expr(c.Operand) + ").map(|v_| " + Cast("v_", fnn, tn, c) + ")";
		}
		if (from.SpecialType == SpecialType.System_Object && c.Operand is IInvocationOperation cl && cl.TargetMethod.Name == "Clone" && SymbolEqualityComparer.Default.Equals(Strip(cl.Instance).Type, to) && to is IArrayTypeSymbol) return Expr(Strip(cl.Instance)) + ".copy()";
		if (Facts.IsText(to) && Facts.IsText(from)) return Expr(c.Operand);
		if (Translator.AnyEntity(to) && Translator.AnyEntity(from)) return Expr(c.Operand);
		if (Translator.AnyEntity(to) && Translator.EntityKind(from) != null) return "Entity::from(" + Expr(c.Operand) + ")";
		if (Translator.AnyEntity(from) && Translator.EntityKind(to) is string ek) return Expr(c.Operand) + ".as_" + ek + "()";
		// A sequence is a list: the list itself, or the elements of an array or set as they are now.
		if (Translator.IsSequence(to) && Translator.ListBase(from) != null) return ListOf(c.Operand, false);
		if (Translator.IsSequence(to)) return from.ToDisplayString().StartsWith("System.Linq.IOrderedEnumerable<") || Kind(from) == "List" || Translator.JustList(from) || Translator.IsSequence(from) || from.ToDisplayString().EndsWith(".KeyCollection") ? Expr(c.Operand) : Kind(from) is "Set" or "Map" || from is IArrayTypeSymbol { Rank: 1 } ? Receiver(c.Operand) + ".to_list()" : throw No(c, "a sequence of " + from.ToDisplayString());
		if (from is INamedTypeSymbol fc && to is INamedTypeSymbol tc && (fc.TypeKind == TypeKind.Class || Translator.Marker(Translator.Root(fc))) && Translator.Is(fc, tc)) return Expr(c.Operand);
		if (from is INamedTypeSymbol fd && to is INamedTypeSymbol td && (td.TypeKind == TypeKind.Class || Translator.Marker(Translator.Root(td))) && !Facts.IsCut(td) && Translator.Is(td, fd))
			return "{\nlet c_ = " + Expr(c.Operand) + ";\nif " + (c.IsTryCast ? "" : "c_.is_null() || ") + _t.Test(td) + "(&c_) { c_ } else { " + (c.IsTryCast ? "Default::default()" : "throw(\"InvalidCastException\")") + " }\n}";
		// The words of a text with their names, for a text that is chosen later.
		if (Facts.IsAny(to) && Bare(c.Operand) is IAnonymousObjectCreationOperation words) return "Any::words(&[" + string.Join(", ", words.Initializers.OfType<ISimpleAssignmentOperation>().Select(v => "(\"" + ((IPropertyReferenceOperation)v.Target).Property.Name + "\", " + Word(v.Value) + ")")) + "])";
		if (Facts.Play && to is IArrayTypeSymbol { ElementType: { SpecialType: SpecialType.System_Object } } && from is IArrayTypeSymbol { ElementType: var fe } && Facts.IsText(fe)) return Expr(c.Operand);
		if (Facts.IsAny(to)) return Translator.EntityKind(from) != null ? "Any::Entity(Entity::from(" + Expr(c.Operand) + "))" : Translator.AnyEntity(from) ? "Any::Entity(" + Expr(c.Operand) + ")" : from.IsReferenceType && from.SpecialType != SpecialType.System_String ? "Any::object(" + Expr(c.Operand) + ")" : "Any::of(" + Expr(c.Operand) + ")";
		if (Facts.IsAny(from)) return Translator.EntityKind(to) is string ak ? Expr(c.Operand) + ".as_" + ak + "()" : to.IsReferenceType ? Expr(c.Operand) + ".to::<" + _t.Type(to, c.Syntax) + ">()" : Expr(c.Operand) + ".value::<" + _t.Type(to, c.Syntax) + ">()";
		if (Facts.IsSource(to) && Facts.IsSource(from)) return Expr(c.Operand);
		if (Facts.IsCut(to)) return Facts.IsCut(from) ? Expr(c.Operand) : throw No(c);
		string f = Translator_Prim(from), t = Translator_Prim(to);
		if (f != null && t != null) return Cast(Expr(c.Operand), f, t, c);
		if (Facts.Play && from is IArrayTypeSymbol { ElementType: { SpecialType: SpecialType.System_String } } && to is IArrayTypeSymbol { ElementType: { SpecialType: SpecialType.System_Object } }) return "crate::given::words_array(&" + Expr(c.Operand) + ")";
		throw No(c, "a conversion from " + from.ToDisplayString() + " to " + to.ToDisplayString());
	}

	string NewArray(IArrayCreationOperation a)
	{
		if (Facts.IsCut(a.Type)) return Cut(a, "new " + a.Type.ToDisplayString());
		if (a.DimensionSizes.Length == 2 && a.Initializer == null) return "Arr2::<" + _t.Type(((IArrayTypeSymbol)a.Type).ElementType, a.Syntax) + ">::new(" + Expr(a.DimensionSizes[0]) + ", " + Expr(a.DimensionSizes[1]) + ")";
		if (a.DimensionSizes.Length == 2 && a.Initializer.ElementValues.All(v => v is IArrayInitializerOperation)) return "Arr2::<" + _t.Type(((IArrayTypeSymbol)a.Type).ElementType, a.Syntax) + ">::from_vec(" + Expr(a.DimensionSizes[0]) + ", " + Expr(a.DimensionSizes[1]) + ", vec![" + string.Join(", ", a.Initializer.ElementValues.SelectMany(v => ((IArrayInitializerOperation)v).ElementValues).Select(Expr)) + "])";
		if (a.DimensionSizes.Length == 3 && a.Initializer == null) return "Arr3::<" + _t.Type(((IArrayTypeSymbol)a.Type).ElementType, a.Syntax) + ">::new(" + string.Join(", ", a.DimensionSizes.Select(Expr)) + ")";
		if (a.DimensionSizes.Length != 1) throw No(a, "an array with several dimensions");
		string el = _t.Type(((IArrayTypeSymbol)a.Type).ElementType, a.Syntax);
		if (a.Initializer == null) return "Arr::<" + el + ">::new(" + Expr(a.DimensionSizes[0]) + ")";
		return "Arr::<" + el + ">::from_vec(vec![" + string.Join(", ", a.Initializer.ElementValues.Select(Expr)) + "])";
	}

	string Create(IObjectCreationOperation o)
	{
		if (Facts.Play && o.Type.Name == "ArraySegment" && o.Arguments.Length == 3) return "Segment { array: " + Expr(o.Arguments[0].Value) + ", offset: " + Expr(o.Arguments[1].Value) + ", count: " + Expr(o.Arguments[2].Value) + " }";
		if (Translator.IsBox(o.Type)) return "Ref::new(Boxed { value: Var::new(" + (o.Arguments.Length == 0 ? "Default::default()" : Expr(o.Arguments[0].Value)) + ") })";
		if (Translator.IsPair(o.Type)) return "Ref::new(Pair { item1: Var::new(" + Expr(o.Arguments[0].Value) + "), item2: Var::new(" + Expr(o.Arguments[1].Value) + ") })";
		if (Translator.IsTriple(o.Type)) return "Ref::new(Triple { item1: Var::new(" + Expr(o.Arguments[0].Value) + "), item2: Var::new(" + Expr(o.Arguments[1].Value) + "), item3: Var::new(" + Expr(o.Arguments[2].Value) + ") })";
		// Something only a client shows: what it is made of counts.
		if (Facts.Play && Facts.IsCut(o.Type)) { string ce = string.Concat(o.Arguments.Select(a => Outside(a.Value))) + (o.Initializer == null ? "" : string.Concat(o.Initializer.Initializers.OfType<ISimpleAssignmentOperation>().Select(a => Outside(a.Value)))); return ce == "" ? "Cut" : "{\n" + ce + "Cut\n}"; }
		if (o.Type.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T) return o.Arguments.Length == 1 ? "Some(" + Expr(o.Arguments[0].Value) + ")" : "None";
		if (Kind(o.Type) is "Set" or "List" && o.Initializer == null && o.Arguments.Length == 1 && Translator.IsSequence(o.Arguments[0].Parameter.Type) && (Kind(o.Type) == "Set" ? Strip(o.Arguments[0].Value).Type is { } st && Kind(st) != "Set" : Kind(Strip(o.Arguments[0].Value).Type) != "List"))
			return Expr(o.Arguments[0].Value) + (Kind(o.Type) == "Set" ? ".to_set()" : ".copy()");
		if (Facts.IsSource(o.Type)) { string se = Effects(o.Arguments.Select(a => a.Value)); return (se == "" ? "" : "{\n" + se) + "Source(\"" + o.Type.Name + "\")" + (se == "" ? "" : "\n}"); }
		// What a recipe group is called is the client's text.
		if (Facts.Play && o.Type.ToDisplayString() == "Terraria.RecipeGroup" && o.Arguments[0].Value.Type?.SpecialType == SpecialType.System_String) return _t.Method(((INamedTypeSymbol)o.Type).InstanceConstructors.Single(c => c.Parameters[0].Type.SpecialType != SpecialType.System_String), o.Syntax) + "(g, Default::default(), " + Expr(o.Arguments[1].Value) + ")";
		string make;
		if (Kind(o.Type) == "Stack") make = "DoubleStack::new()"; else
		if (o.Type.ToDisplayString() == "Terraria.Tile") make = o.Arguments.Length == 0 ? "g.loose.add()" : throw No(o, "a tile copy");
		else if (o.Type.ToDisplayString() == "Terraria.Utilities.UnifiedRandom") make = o.Arguments.Length == 1 ? "Ref::new(Rand::new(" + Expr(o.Arguments[0].Value) + "))" : Facts.Play ? "Ref::new(crate::given::clock_random())" : throw No(o, "a random stream seeded by the clock");
		else if (Kind(o.Type) is "List" or "Set" && o.Arguments.Length == 1 && o.Arguments[0].Parameter.Name == "collection" && SymbolEqualityComparer.Default.Equals(Strip(o.Arguments[0].Value).Type, o.Type)) make = Receiver(Strip(o.Arguments[0].Value)) + ".copy()";
		else if (Kind(o.Type) != null || Translator.JustList(o.Type)) { string t = _t.Type(o.Type, o.Syntax); make = o.Arguments.Length == 0 || o.Arguments[0].Parameter.Name == "capacity" && Pure(o.Arguments[0].Value) ? t.Replace("<", "::<").Replace("::<" + "'", "<'") + "::new()" : throw No(o, "a collection made from another"); int k = t.IndexOf('<'); make = t.Substring(0, k) + "::" + t.Substring(k) + "::new()"; }
		else if (o.Type.IsValueType && o.Arguments.Length == 0) make = _t.Type(o.Type, o.Syntax) + "::default()";
		else if (o.Type.IsValueType || !o.Constructor.IsImplicitlyDeclared) { var args = Args(o.Arguments, out string pre, out string post); make = Call(o.Constructor, null, args, o, pre, post); }
		else
		{
			make = _t.Fresh((INamedTypeSymbol)o.Type, o.Syntax);
			string bi = _t.BaseInit((INamedTypeSymbol)o.Type, "&n_", o.Syntax);
			if (bi != "") make = "{\nlet n_ = " + make + ";\n" + bi + "n_\n}";
		}
		if (o.Initializer == null) return make;
		string s = "{\nlet mut o_ = " + make + ";\n";
		foreach (var i in o.Initializer.Initializers)
		{
			if (i is ISimpleAssignmentOperation a && a.Target is IMemberReferenceOperation m && (m is IFieldReferenceOperation || (m is IPropertyReferenceOperation pr && Translator.IsAuto(pr.Property))))
			{
				if (Facts.IsCut(m.Type) || Facts.IsText(m.Type)) { if (!Icon(a.Value)) s += Effects(new[] { a.Value }); continue; }
				string n = _t.InstanceField(m.Member, m.Type, i.Syntax);
				s += o.Type.IsValueType ? "o_." + n + " = " + Expr(a.Value) + ";\n" + Overlay(m, "o_.") : "o_." + n + ".set(" + Expr(a.Value) + ");\n";
			}
			else if (Facts.Play && i is ISimpleAssignmentOperation { Target: IPropertyReferenceOperation { Property: { IsIndexer: false, SetMethod: { } own1 } } } set1 && Translator.IsSource(own1) && !own1.IsVirtual && !own1.IsOverride) s += _t.Method(own1, i.Syntax) + "(g, " + (o.Type.IsValueType ? "&mut o_" : "&o_") + ", " + Expr(set1.Value) + ");\n";
			else if (i is ISimpleAssignmentOperation { Target: IPropertyReferenceOperation { Property: { IsIndexer: true } } ix } bit && o.Type.ToDisplayString() == "Terraria.BitsByte") s += "bits_byte::set_item(g, &mut o_, " + Expr(ix.Arguments[0].Value) + ", " + Expr(bit.Value) + ");\n";
			else if (i is IInvocationOperation add && add.TargetMethod.Name == "Add" && Kind(o.Type) is "List" or "Set") s += "o_.add(" + Expr(((IInvocationOperation)i).Arguments[0].Value) + ");\n";
			else if (i is IInvocationOperation put && put.TargetMethod.Name == "Add" && Kind(o.Type) == "Map") s += "o_.add(" + Expr(put.Arguments[0].Value) + ", " + Expr(put.Arguments[1].Value) + ");\n";
			// `list = { 1, 2 }`: into the list that is there.
			else if (i is IMemberInitializerOperation { InitializedMember: IFieldReferenceOperation mf } mi && Kind(mf.Type) is "List" or "Set" && !o.Type.IsValueType && mi.Initializer.Initializers.All(x => x is IInvocationOperation { TargetMethod: { Name: "Add" } }))
				s += string.Concat(mi.Initializer.Initializers.Select(x => "o_." + _t.InstanceField(mf.Member, mf.Type, i.Syntax) + ".get().add(" + Expr(((IInvocationOperation)x).Arguments[0].Value) + ");\n"));
			// `new X { { a, b } }`: the class's own `Add`.
			else if (i is IInvocationOperation { TargetMethod: { Name: "Add" } } own && Translator.IsSource(own.TargetMethod) && !own.TargetMethod.IsVirtual) s += _t.Method(own.TargetMethod, i.Syntax) + "(g, &o_" + string.Concat(own.Arguments.Select(x => ", " + Expr(x.Value))) + ");\n";
			else throw No(i, "an initializer");
		}
		return s + "o_\n}";
	}

	/// The arguments in the order C# evaluates them. `pre` and `post` go around the call: a `ref` to a field or an array element works on a copy.
	List<(IParameterSymbol, string, bool)> Args(IEnumerable<IArgumentOperation> args, out string pre, out string post)
	{
		var r = new List<(IParameterSymbol, string, bool)>();
		pre = post = "";
		var cells = new Dictionary<string, string>();
		string then = ""; bool late = false;
		foreach (var a in args)
		{
			if (a.Parameter.RefKind is RefKind.Ref or RefKind.Out && _t.Aliased(a.Parameter.ContainingSymbol as IMethodSymbol))
			{
				var q = a.Value is IDeclarationExpressionOperation dq ? new Place { Text = Hoist(dq) } : PlaceOf(a.Value) ?? throw No(a, "a ref argument");
				if (q.Var && q.Field == null) { r.Add((a.Parameter, "&" + q.Text, true)); continue; }
				if (q.Var || args.Any(o => o.Parameter.RefKind == RefKind.None && !Pure(o.Value))) throw No(a, "a shared ref argument");
				if (!cells.TryGetValue(q.Text, out string cell))
				{
					cells[q.Text] = cell = "r" + ++_n + "_";
					pre += $"let {cell} = Var::new({q.Text});\n"; post += $"{q.Text} = {cell}.get();\n";
				}
				r.Add((a.Parameter, "&" + cell, true));
				continue;
			}
			if (Translator.Dropped(a.Parameter.Type)) { if (a.Parameter.Type.Name != "Func" && (!Pure(a.Value) && a.ArgumentKind != ArgumentKind.ParamArray || a.Value.DescendantsAndSelf().Any(o => o is IInvocationOperation or IAssignmentOperation))) throw No(a, "an argument with effects that is left out"); continue; }
			if (a.Parameter.RefKind == RefKind.None || a.Parameter.RefKind == RefKind.In) { r.Add((a.Parameter, Expr(a.Value), Pure(a.Value))); continue; }
			if (a.Value is IDeclarationExpressionOperation d) { r.Add((a.Parameter, "&mut " + Hoist(d), true)); continue; }
			if (a.Value is IDiscardOperation) { r.Add((a.Parameter, "&mut Default::default()", true)); continue; }
			var p = PlaceOf(a.Value) ?? throw No(a, "a ref argument");
			if (!p.Var) { r.Add((a.Parameter, "&mut " + p.Text, true)); continue; }
			int n = ++_n;
			if (args.Any(o => !Pure(o.Value)))
			{
				if (!Facts.Play || !Reads(a.Value) && !args.All(o => o == a || Pure(o.Value)) || args.Any(o => !Reads(o.Value) && o.Parameter.RefKind != RefKind.None)) throw No(a, "a ref to a field next to an argument with effects");
				late = true;
			}
			pre += Hold($"f{n}_", p.Text); then += $"let mut m{n}_ = f{n}_.get();\n";
			post += $"f{n}_.set(m{n}_);\n";
			r.Add((a.Parameter, $"&mut m{n}_{p.Field}", true));
		}
		// The other arguments first, in their order; then the call sees the variable as they left it.
		for (int k = 0; late && k < r.Count; k++) if (!r[k].Item3) { string b = "b" + ++_n + "_"; pre += "let " + b + " = " + r[k].Item2 + ";\n"; r[k] = (r[k].Item1, b, true); }
		pre += then;
		return r;
	}
	/// The number of a net module: its place in `NetworkInitializer.Load`.
	int Module(ITypeSymbol kind)
	{
		var all = kind.ContainingAssembly.GetTypeByMetadataName("Terraria.Initializers.NetworkInitializer").GetMembers("Load").Single().DeclaringSyntaxReferences[0].GetSyntax().DescendantNodes().OfType<InvocationExpressionSyntax>().ToList();
		int n = all.FindIndex(x => x.ToString().Contains("<" + (kind.ContainingType == null ? "" : kind.ContainingType.Name + ".") + kind.Name + ">"));
		return n >= 0 ? n : throw new Exception("no net module " + kind);
	}
	/// The arguments in the order of the parameters, computed in the order they are written in.
	string InOrder(IInvocationOperation i, Func<IEnumerable<string>, string> call)
	{
		var args = Args(i.Arguments); string pre = "";
		if (i.Arguments.Where(a => !Reads(a.Value)).Count() > 1 && i.Arguments.Zip(i.Arguments.Skip(1), (a, b) => a.Parameter.Ordinal < b.Parameter.Ordinal).Contains(false))
			for (int k = 0; k < args.Count; k++) if (!args[k].Item3) { string b = "b" + ++_n + "_"; pre += "let " + b + " = " + args[k].Item2 + ";\n"; args[k] = (args[k].Item1, b, true); }
		string c = call(args.OrderBy(a => a.Item1.Ordinal).Select(a => a.Item2));
		return pre == "" ? c : "{\n" + pre + c + "\n}";
	}
	List<(IParameterSymbol, string, bool)> Args(IEnumerable<IArgumentOperation> args)
	{
		var r = Args(args, out string pre, out _);
		return pre == "" ? r : throw No(args.First(), "a ref argument here");
	}

	/// A name for a place. What the place hangs on gets a name too: a reference that `get()` gives lives only for its statement.
	static string Hold(string name, string text)
	{
		int depth = 0, cut = -1;
		if (text.StartsWith("unsafe { "))
		{
			int end = 8, open = 1;
			while (open > 0) { if (text[end] == '{') open++; else if (text[end] == '}') open--; end++; }
			string inner = text.Substring(9, end - 11); int at = inner.LastIndexOf(".get().");
			if (at >= 0 && inner.Substring(at).IndexOf('(') == 4 && !inner.Substring(at + 6).TrimEnd(')', '(').Contains('(')) return "let h" + name + " = " + inner.Substring(0, at + 6) + ";\nlet " + name + " = &unsafe { h" + name + inner.Substring(at + 6) + " }" + text.Substring(end) + ";\n";
		}
		for (int k = 0; k + 6 <= text.Length; k++)
		{
			if (text[k] is '(' or '{' or '[') depth++; else if (text[k] is ')' or '}' or ']') depth--;
			if (depth == 0 && string.CompareOrdinal(text, k, ".get()", 0, 6) == 0) { cut = k + 6; k += 5; }
		}
		return cut < 0 || cut == text.Length ? "let " + name + " = &" + text + ";\n" : "let h" + name + " = " + text.Substring(0, cut) + ";\nlet " + name + " = &h" + name + text.Substring(cut) + ";\n";
	}
	/// It changes nothing: variables, and the getters of properties.
	static bool Reads(IOperation op) => !op.DescendantsAndSelf().Any(o => o is IInvocationOperation or IAssignmentOperation or IIncrementOrDecrementOperation or IObjectCreationOperation);
	static IOperation Bare(IOperation op) { while (op is IConversionOperation c) op = c.Operand; return op; }

	string Invoke(IInvocationOperation i)
	{
		var m = i.TargetMethod; string cls = m.ContainingType.ToDisplayString();
		if (cls == "Terraria.WorldBuilding.GenerationProgress") return "g.progress." + _t.MethodName(m) + "(" + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
		if (cls == "Terraria.Utilities.UnifiedRandom")
			return (IsGenRand(i.Instance) ? "g.rand" : Receiver(i.Instance)) + "." + _t.MethodName(m) + "(" + string.Join(", ", Args(i.Arguments).OrderBy(a => a.Item1.Ordinal).Select(a => a.Item2)) + ")";
		if (cls == "System.Math" || cls == "Microsoft.Xna.Framework.MathHelper")
			return (cls == "System.Math" ? "math::" : "math_helper::") + Translator.Snake(m.Name) + (m.Name is "Abs" or "Max" or "Min" or "Sign" or "Clamp" && cls == "System.Math" ? "_" + Translator_Prim(m.Parameters[0].Type) : "") + (m.Name == "Round" && m.Parameters.Length > 1 ? "_" + m.Parameters.Length : "")
				+ "(" + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
		if (cls is "float" or "double" && m.Name is "IsNaN" or "IsInfinity") return "(" + Expr(i.Arguments[0].Value) + ")." + (m.Name == "IsNaN" ? "is_nan" : "is_infinite") + "()";
		if (cls == "Terraria.Utils" && m.Name == "Clamp" && m.IsGenericMethod) return "math::clamp(" + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
		if (cls == "Terraria.Utils" && m.Name is "NextFromList" or "SelectRandom" && m.IsGenericMethod) return (IsGenRand(i.Arguments[0].Value) ? "g.rand" : Receiver(i.Arguments[0].Value)) + ".next_from_list(&" + Expr(i.Arguments[1].Value) + ")";
		if (cls == "System.Array" && m.Name == "GetLength") return ListOf(i.Instance, true) + ".get_length(" + Expr(i.Arguments[0].Value) + ")";
		if (cls == "System.Array" && m.Name == "Clear") return Receiver(Bare(i.Arguments[0].Value)) + ".clear_range(" + Expr(i.Arguments[1].Value) + ", " + Expr(i.Arguments[2].Value) + ")";
		// `Utils.Max(a, b, ...)`: the first, unless a later one is greater.
		if (cls == "Terraria.Utils" && m.Name == "Max" && m.IsGenericMethod && i.Arguments[0].Value is IArrayCreationOperation { Initializer: { } mx } && mx.ElementValues.All(Pure)) return mx.ElementValues.Skip(1).Aggregate(Expr(mx.ElementValues[0]), (a, b) => "math::greater(" + a + ", " + Expr(b) + ")");
		if (cls == "Terraria.Utils" && m.Name == "Swap" && m.IsGenericMethod)
		{
			Place a = PlaceOf(i.Arguments[0].Value) ?? throw No(i), b = PlaceOf(i.Arguments[1].Value) ?? throw No(i);
			return "{\nlet s_ = " + Load(a) + ";\nlet w_ = " + Load(b) + ";\n" + Store(a, "w_") + Store(b, "s_") + "}";
		}
		if (cls == "System.Array" && m.Name == "Resize" && PlaceOf(i.Arguments[0].Value) is Place { Pure: true } rz) return "{\nlet z_ = " + Load(rz) + ".resized(" + Expr(i.Arguments[1].Value) + ");\n" + Store(rz, "z_") + "}";
		if (cls == "Terraria.Utils" && m.Name == "IndexInRange") return "{\nlet k_ = " + Expr(i.Arguments[1].Value) + ";\nk_ >= 0 && k_ < " + ArrayOf(i.Arguments[0].Value, false) + ".len()\n}";
		if (Facts.Play && cls == "string" && m.Name == "Concat" && m.Parameters.Length == 1 && i.Arguments[0].Value is IConversionOperation { Operand: { Type: { SpecialType: SpecialType.System_Double } } boxed }) return "crate::given::number_f64(" + Expr(boxed) + ")";
		if (Facts.Play && cls == "string" && m.Name == "Replace" && m.Parameters[0].Type.SpecialType == SpecialType.System_String) return "crate::given::replace(&" + Expr(i.Instance) + ", &" + Expr(i.Arguments[0].Value) + ", &" + Expr(i.Arguments[1].Value) + ")";
		if (Facts.Play && cls == "string" && m.Name == "IndexOf" && m.Parameters.Length == 1 && m.Parameters[0].Type.SpecialType == SpecialType.System_Char) return "crate::given::index_of(&" + Expr(i.Instance) + ", " + Expr(i.Arguments[0].Value) + ")";
		if (Facts.Play && cls == "string" && m.Name == "Substring" && m.Parameters.Length == 1) return "crate::given::substring(&" + Expr(i.Instance) + ", " + Expr(i.Arguments[0].Value) + ")";
		if (cls == "string" && m.Name is "IsNullOrWhiteSpace" or "IsNullOrEmpty") return Expr(i.Arguments[0].Value) + "." + Translator.Snake(m.Name) + "()";
		// A static event: every method the program adds to it, in the order it is added.
		if (m.MethodKind == MethodKind.DelegateInvoke && i.Instance is IEventReferenceOperation { Event: { IsStatic: true } sev } && i.Arguments.Length == 0) return "{\n" + string.Concat(_t.Subscribers(sev, i.Syntax).Select(s => _t.Method(s, i.Syntax) + "(g);\n")) + "}";
		if (Facts.Play && m.MethodKind == MethodKind.DelegateInvoke && i.Instance is IEventReferenceOperation { Event: { IsStatic: true } aev })
		{
			var ea = i.Arguments.OrderBy(a => a.Parameter.Ordinal).ToList();
			return "{\n" + string.Concat(ea.Select((a, k) => "let e" + k + "_ = " + Expr(a.Value) + ";\n")) + string.Concat(_t.Subscribers(aev, i.Syntax).Select(s => _t.Method(s, i.Syntax) + "(g" + string.Concat(ea.Select((a, k) => ", " + "e" + k + "_" + (Translator_Prim(a.Parameter.Type) == null ? ".clone()" : ""))) + ");\n")) + "}";
		}
		// How a layer sorts is kept by its name, as the state file has it: the layers are made once, each with its own lambda.
		if (Facts.Play && m.MethodKind == MethodKind.DelegateInvoke && i.Instance is IFieldReferenceOperation { Field: { Name: "SortingMethod" }, Instance: { } sl } sf)
		{
			string ty = _t.Type(sf.Type, i.Syntax), arms = "";
			foreach (var lf in ((INamedTypeSymbol)sf.Field.ContainingType.ContainingType.GetTypeMembers("ItemSortingLayers").Single()).GetMembers().OfType<IFieldSymbol>())
			{
				var lx = ((VariableDeclaratorSyntax)lf.DeclaringSyntaxReferences[0].GetSyntax()).Initializer.Value;
				var lo = (IObjectCreationOperation)_t.Model(lx.SyntaxTree).GetOperation(lx);
				arms += SymbolDisplay.FormatLiteral((string)lo.Arguments[0].Value.ConstantValue.Value, true) + " => " + Expr(lo.Arguments[1].Value) + ",\n";
			}
			return "{\nlet f_: " + ty + " = match " + Expr(sl) + ".name.get().0.as_deref().unwrap_or(\"\") {\n" + arms + "_ => throw(\"NullReferenceException\"),\n};\nf_.f()(g, " + string.Join(", ", i.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => Expr(a.Value))) + ")\n}";
		}
		if (m.MethodKind == MethodKind.DelegateInvoke) return Receiver(i.Instance) + ".f()(" + string.Join(", ", new[] { "g" }.Concat(Args(i.Arguments).OrderBy(a => a.Item1.Ordinal).Select(a => a.Item2))) + ")";
		if (m.ContainingType.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T && m.Name == "GetValueOrDefault" && m.Parameters.Length == 0) return Expr(i.Instance) + ".unwrap_or_default()";
		if (m.Name == "GetEnumerator" && Translator.IsEnumerator(m.ReturnType)) return "Enumerator::new(&" + ListOf(i.Instance, false) + ")";
		if (m.Name == "MoveNext" && Translator.IsEnumerator(m.ContainingType)) return Receiver(i.Instance) + ".move_next()";
		if (Kind(m.ContainingType) is string kind)
		{
			string name = Translator.Snake(m.Name);
			if (Facts.Play && kind == "List" && m.Name == "Find" && m.Parameters.Length == 1)
			{
				int n = ++_n;
				return "{\nlet q" + n + "_ = " + ListOf(i.Instance, false) + (PlaceOf(i.Instance) is Place { Var: false } ? ".clone()" : "") + ";\nlet f" + n + "_: " + _t.Type(m.Parameters[0].Type, i.Syntax) + " = " + Expr(i.Arguments[0].Value) + ";\nq" + n + "_.find_where(|x_| f" + n + "_.f()(g, x_))\n}";
			}
			if (kind == "List" && m.Name is "FindAll" or "FindIndex" or "RemoveAll" && m.Parameters.Length == 1)
			{
				int n = ++_n;
				return "{\nlet q" + n + "_ = " + ListOf(i.Instance, false) + (PlaceOf(i.Instance) is Place { Var: false } ? ".clone()" : "") + ";\nlet f" + n + "_: " + _t.Type(m.Parameters[0].Type, i.Syntax) + " = " + Expr(i.Arguments[0].Value) + ";\nq" + n + "_." + (m.Name == "FindAll" ? "filter" : m.Name == "RemoveAll" ? "remove_all" : "find_index") + "(|x_| f" + n + "_.f()(g, x_))\n}";
			}
			// The read-only view is the list itself.
			if (kind == "List" && m.Name == "AsReadOnly") return ListOf(i.Instance, false) + ".clone()";
			if (Facts.Play && kind == "List" && m.Name == "Sort" && m.Parameters.Length == 1 && Bare(i.Arguments[0].Value).Type is INamedTypeSymbol { TypeKind: TypeKind.Class } ct && ct.GetMembers("Compare").OfType<IMethodSymbol>().SingleOrDefault() is { } compare)
				return "{\nlet f_ = " + Expr(Bare(i.Arguments[0].Value)) + ";\n" + ListOf(i.Instance, false) + ".sort(|a_, b_| " + _t.Method(compare, i.Syntax) + "(g, &f_, a_, b_));\n}";
			if (Facts.Play && kind == "List" && m.Name == "Sort" && m.Parameters.Length == 0 && ((INamedTypeSymbol)m.ContainingType).TypeArguments[0].SpecialType == SpecialType.System_Int32) return ListOf(i.Instance, false) + ".sort(|a_, b_| a_.cmp(&b_) as i32)";
			if (kind == "List" && m.Name == "Sort" && m.Parameters.Length == 1 && m.Parameters[0].Type.TypeKind == TypeKind.Delegate)
			{
				int n = ++_n;
				return "{\nlet f" + n + "_: " + _t.Type(m.Parameters[0].Type, i.Syntax) + " = " + Expr(i.Arguments[0].Value) + ";\n" + ListOf(i.Instance, false) + ".sort(|a_, b_| f" + n + "_.f()(g, a_, b_));\n}";
			}
			bool byRef = m.Name is "Contains" or "IndexOf" or "Remove" or "ContainsKey" or "TryGetValue";
			if (!(m.Name is "Add" or "Clear" or "Contains" or "ContainsKey" or "TryGetValue" or "Remove" or "RemoveAt" or "RemoveRange" or "Insert" or "IndexOf" or "AddRange" or "ToArray" or "Reverse" or "Enqueue" or "Dequeue" or "Peek" || kind == "Stack" && m.Name is "PushFront" or "PushBack" or "PopFront" or "PeekFront") || m.Parameters.Length > 2) throw No(i, "the " + kind + " method " + m.Name);
			var l = Args(i.Arguments).Select(a => a.Item2).ToList();
			if (byRef) l[0] = "&" + l[0];
			return ListOf(i.Instance, false) + "." + name + "(" + string.Join(", ", l) + ")";
		}
		// `Equals` of a struct without one of its own: every field.
		if (cls == "System.ValueType" && m.Name == "Equals" && Unboxed(i.Arguments[0].Value) is var ev && i.Instance is var es && SymbolEqualityComparer.Default.Equals(Unboxed(es).Type, ev.Type)) return "(" + Expr(Unboxed(es)) + " == " + Expr(ev) + ")";
		if (cls == "System.Linq.Enumerable") return Query(i);
		if (cls == "System.Tuple" && m.Name == "Create" && Translator.IsTriple(m.ReturnType)) return "Ref::new(Triple { item1: Var::new(" + Expr(i.Arguments[0].Value) + "), item2: Var::new(" + Expr(i.Arguments[1].Value) + "), item3: Var::new(" + Expr(i.Arguments[2].Value) + ") })";
		if (cls == "System.Tuple" && m.Name == "Create" && Translator.IsPair(m.ReturnType)) return "Ref::new(Pair { item1: Var::new(" + Expr(i.Arguments[0].Value) + "), item2: Var::new(" + Expr(i.Arguments[1].Value) + ") })";
		if (cls == "System.Enum" && m.Name == "HasFlag" && Unboxed(i.Instance) is var hx && Unboxed(i.Arguments[0].Value) is var hy && Pure(hy) && SymbolEqualityComparer.Default.Equals(hx.Type, hy.Type)) return "((" + Expr(hx) + " & " + Expr(hy) + ") == " + Expr(hy) + ")";
		if (cls == "float" && m.Name == "CompareTo" && i.Arguments[0].Value.Type.SpecialType == SpecialType.System_Single) return "crate::given::compare_f32(" + Expr(i.Instance) + ", " + Expr(i.Arguments[0].Value) + ")";
		if (Facts.Play && cls == "string" && m.Name == "Substring" && m.Parameters.Length == 2) return "crate::given::part(&" + Expr(i.Instance) + ", " + Expr(i.Arguments[0].Value) + ", " + Expr(i.Arguments[1].Value) + ")";
		if (cls == "string" && m.Name is "ToLower" or "ToUpper" && m.Parameters.Length == 0) return "crate::given::" + Translator.Snake(m.Name) + "(&" + Expr(i.Instance) + ")";
		if (cls == "Terraria.Utils" && m.Name == "NextFromCollection" && Pure(i.Arguments[1].Value)) return "{\nlet l_ = " + Expr(i.Arguments[1].Value) + ";\nl_.get(" + (IsGenRand(i.Arguments[0].Value) ? "g.rand" : Receiver(i.Arguments[0].Value)) + ".next_i32(l_.count()))\n}";
		if (Facts.Play && cls is "bool" or "byte" or "short" && m.Name == "CompareTo" && i.Arguments[0].Value.Type.ToDisplayString() == cls) return cls == "bool" ? "((" + Expr(i.Instance) + ").cmp(&(" + Expr(i.Arguments[0].Value) + ")) as i32)" : "((" + Expr(i.Instance) + ") as i32 - (" + Expr(i.Arguments[0].Value) + ") as i32)";
		if (Facts.Play && cls == "string" && m.Name == "Compare" && m.Parameters.Length == 3) return "crate::given::compare_words(&" + Expr(i.Arguments[0].Value) + ", &" + Expr(i.Arguments[1].Value) + ")";
		if (cls == "int" && m.Name == "CompareTo" && i.Arguments[0].Value.Type.SpecialType == SpecialType.System_Int32) return "((" + Expr(i.Instance) + ").cmp(&(" + Expr(i.Arguments[0].Value) + ")) as i32)";
		var args = Args(i.Arguments, out string pre, out string post);
		return Call(m, i.Instance, args, i, pre, post);
	}

	/// The queries over lists. They run at once: no list the generator queries changes before the result is used.
	string Query(IInvocationOperation i)
	{
		string name = i.TargetMethod.Name + (i.Arguments.Length == 2 && i.TargetMethod.Parameters[1].Type.TypeKind == TypeKind.Delegate ? "/f" : i.Arguments.Length == 2 ? "/v" : "");
		if (name == "OfType" && i.TargetMethod.TypeArguments[0] is INamedTypeSymbol wanted && ((INamedTypeSymbol)Strip(i.Arguments[0].Value).Type).TypeArguments is { Length: 1 } had && had[0] is INamedTypeSymbol hn && Translator.Is(wanted, hn)) return Expr(Strip(i.Arguments[0].Value)) + ".filter(|x_| " + _t.Test(wanted) + "(&x_))";
		if (name == "ThenBy/f")
		{
			// Every sort keeps the order of equal keys: the later key first, then the one before it.
			var keys = new List<IInvocationOperation>(); IOperation from = i;
			while (from is IInvocationOperation { TargetMethod: { Name: "ThenBy" or "OrderBy" } } q && q.Arguments.Length == 2) { keys.Add(q); from = q.TargetMethod.Name == "OrderBy" ? q.Arguments[0].Value : Strip(q.Arguments[0].Value); if (q.TargetMethod.Name == "OrderBy") break; }
			if (keys[^1].TargetMethod.Name != "OrderBy") throw No(i, "the query " + name);
			string all = "{\nlet mut l_ = " + Expr(from) + ";\n";
			foreach (var q in keys)
			{
				string ty = Translator.Prim(((INamedTypeSymbol)q.TargetMethod.Parameters[1].Type).TypeArguments.Last());
				all += "let f_: " + _t.Type(q.TargetMethod.Parameters[1].Type, i.Syntax) + " = " + Expr(q.Arguments[1].Value) + ";\nl_ = l_." + (ty is "f32" or "f64" ? "order_by_f64(|x_| f_.f()(g, x_) as f64)" : ty is "i32" or "bool" ? "order_by_int(|x_| f_.f()(g, x_) as i32)" : throw No(i, "a query over other numbers")) + ";\n";
			}
			return all + "l_\n}";
		}
		if (Facts.Play && name == "Contains/v") return Expr(i.Arguments[0].Value) + ".contains(&" + Expr(i.Arguments[1].Value) + ")";
		string rust = name switch
		{
			"Skip/v" => "skip", "Concat/v" => "concat", "Except/v" when Facts.Play => "except", "ToList" => "copy", "ToArray" => "to_array", "Any" => "any", "Distinct" => "distinct", "First" => "first", "Last" => "last", "Max" => "max_f64",
			"Min/f" => "min_i32", "Max/f" => "max_i32", "TakeWhile/f" => "take_while", "Select/f" => "select", "SelectMany/f" => "select_many", "Where/f" => "filter", "OrderBy/f" => "order_by_f64", "Any/f" => "any_where", "All/f" when Facts.Play => "all_where", "SingleOrDefault/f" => "single_or_default", "First/f" => "first_where", "Average/f" => "average_f64", "Sum/f" when Facts.Play => "sum_i32",
			_ => throw No(i, "the query " + name),
		};
		if (rust == "order_by_f64" && ((INamedTypeSymbol)i.TargetMethod.Parameters[1].Type).TypeArguments.Last().SpecialType == SpecialType.System_Int32) rust = "order_by_int";
		if (rust.EndsWith("_f64") && (i.Arguments.Length == 2 ? ((INamedTypeSymbol)i.TargetMethod.Parameters[1].Type).TypeArguments.Last() : i.Type).SpecialType != SpecialType.System_Double) throw No(i, "a query over other numbers");
		if (rust.EndsWith("_i32") && i.Type.SpecialType != SpecialType.System_Int32) throw No(i, "a query over other numbers");
		if (i.Arguments.Length > 2) throw No(i, "the query " + name);
		string src = Facts.Play && Kind(Strip(i.Arguments[0].Value).Type) == "Queue" ? Expr(Strip(i.Arguments[0].Value)) + ".to_list()" : Expr(i.Arguments[0].Value);
		if (i.Arguments.Length == 1) return src + "." + rust + "()";
		if (!name.EndsWith("/f")) return src + "." + rust + "(" + (rust is "concat" or "except" ? "&" : "") + Expr(i.Arguments[1].Value) + ")";
		int n = ++_n;
		return "{\nlet q" + n + "_ = " + src + ";\nlet f" + n + "_: " + _t.Type(i.TargetMethod.Parameters[1].Type, i.Syntax) + " = " + Expr(i.Arguments[1].Value) + ";\nq" + n + "_." + rust + "(|x_| f" + n + "_.f()(g, x_))\n}";
	}

	/// A call. Rust evaluates arguments left to right, as C# does; when the C# text names them in another order they are computed first.
	string Call(IMethodSymbol m, IOperation inst, List<(IParameterSymbol p, string e, bool pure)> args, IOperation at, string pre = "", string post = "")
	{
		if (args.Zip(args.Skip(1)).Any(z => z.First.p.Ordinal > z.Second.p.Ordinal) && args.Count(a => !a.pure) > 0)
		{
			int n = ++_n;
			pre += string.Concat(args.Select((a, k) => $"let a{n}_{k} = {a.e};\n"));
			args = args.Select((a, k) => (a.p, $"a{n}_{k}", true)).ToList();
		}
		var ps = args.OrderBy(a => a.p.Ordinal).Select(a => a.e).ToList();
		string self = null;
		string ext = m.ContainingType.DeclaringSyntaxReferences.Length == 0 ? Extern(m.ContainingType) : null;
		if (!m.IsStatic && m.MethodKind != MethodKind.Constructor)
		{
			if (ext != null && m.Name is "Inflate" or "Offset" or "Normalize" && PlaceOf(inst) is Place { Var: true } xp) { pre += Hold("v_", xp.Text) + "let mut t_ = v_.get();\n"; self = "t_" + (xp.Field ?? ""); post += "v_.set(t_);\n"; }
			else if (ext != null) self = Expr(inst);
			else if (inst.Type.ToDisplayString() == "Terraria.Tile") self = Expr(inst);
			else if (inst.Type.IsValueType)
			{
				var p = PlaceOf(inst);
				if (p != null && !p.Var) self = p.Text == "this" ? (_m is { MethodKind: MethodKind.Constructor } ? "&mut this" : "this") : "&mut " + p.Text;
				else if (p != null && _t.Mutates(m))
				{
					pre += Hold("v_", p.Text) + "let mut t_ = v_.get();\n"; self = "&mut t_" + (p.Field ?? ""); post += "v_.set(t_);\n";
				}
				else self = "&mut { " + Expr(inst) + " }";
			}
			else self = inst is IInstanceReferenceOperation ? "this" : "&" + Receiver(inst);
		}
		string call;
		if (ext != null)
		{
			string name = _t.MethodName(m);
			call = self != null ? self + "." + name + "(" + string.Join(", ", ps) + ")" : ext + "::" + name + "(" + string.Join(", ", ps) + ")";
		}
		else
		{
			if (Facts.Play && self == "this" && m.ContainingType.IsValueType && args.Any(a => !a.pure && a.e.Contains("this")))
			{
				int n = ++_n;
				pre += string.Concat(ps.Select((a, k) => $"let s{n}_{k} = {a};\n")); ps = ps.Select((a, k) => $"s{n}_{k}").ToList();
			}
			if (self != null) ps.Insert(0, self);
			ps.Insert(0, "g");
			var kind = m.IsStatic || inst == null ? null : (inst is IInstanceReferenceOperation && _t.Self != null ? _t.Self : inst.Type as INamedTypeSymbol);
			if (Translator.AnyEntity(kind) && Translator.OfEntity(m)) { call = _t.Method(m, at.Syntax, kind) + "(" + string.Join(", ", ps) + ")"; goto called; }
			if (Translator.KindOfEntity(kind))
			{
				if (!(inst.Syntax is BaseExpressionSyntax) && (m.IsVirtual || m.IsOverride)) m = Translator.EntityMethod(kind, m);
				call = _t.Method(m, at.Syntax, kind) + "(" + string.Join(", ", ps) + ")";
				goto called;
			}
			bool virt = !m.IsStatic && !m.ContainingType.IsValueType && (m.IsVirtual || m.IsAbstract || m.IsOverride) && !(inst?.Syntax is BaseExpressionSyntax);
			call = (virt ? _t.Virtual(m, at.Syntax) : _t.Method(m, at.Syntax)) + "(" + string.Join(", ", ps) + ")";
		}
	called:
		if (m.ReturnsVoid && post != "") return "{\n" + pre + call + ";\n" + post + "}";
		if (post != "") return "{\n" + pre + "let r_ = " + call + ";\n" + post + "r_\n}";
		return pre == "" ? call : "{\n" + pre + call + "\n}";
	}
}

/// Plan 75, 15b-0: the state of the running game as Rust types, from the list tools/worldgen-translate/state.txt.
static class GameState
{
	public static int Write(Translator t, Compilation c, List<string> list, List<string> play, string dir)
	{
		// `out NAME`: not part of the game's state. A name that ends in a dot is a namespace, any other a type with what is nested in it. `in NAME`: an exception to that.
		var rules = list.Select(l => l.Split(' ', 2)).Select(l => (inside: l[0] == "in", name: l[1].Trim())).ToList();
		bool Match(string f, string n) => n.EndsWith(".") ? f.StartsWith(n) : f == n || f.StartsWith(n + ".") || f.StartsWith(n + "<");
		bool Outside(string f) => f != "Terraria.Initializers.WingStatsInitializer" && rules.Any(r => !r.inside && Match(f, r.name)) && !rules.Any(r => r.inside && Match(f, r.name));
		var known = new Dictionary<ISymbol, bool>(SymbolEqualityComparer.Default);
		Facts.Outside = s => s.TypeKind != TypeKind.TypeParameter && s.TypeKind != TypeKind.Enum && s.TypeKind != TypeKind.Array && (known.TryGetValue(s, out bool o) ? o : known[s] = Outside(s.ToDisplayString()));
		IEnumerable<INamedTypeSymbol> All(INamespaceOrTypeSymbol n) => n.GetMembers().OfType<INamespaceOrTypeSymbol>().SelectMany(m => m is INamedTypeSymbol t ? All(t).Prepend(t) : All(m));
		foreach (var s in All(c.Assembly.GlobalNamespace).Where(s => Translator.IsSource(s) && !s.IsGenericType && s.TypeKind is TypeKind.Class or TypeKind.Struct && !s.IsImplicitlyDeclared && !Facts.Outside(s)).OrderBy(s => s.ToDisplayString(), StringComparer.Ordinal))
		{
			t.WholeStatics(s);
			if (s.GetMembers().Any(m => m.IsStatic && m is IFieldSymbol { IsConst: false }) || s.StaticConstructors.Any(m => !m.IsImplicitlyDeclared)) t.Starting.Add(s);
		}
		while (t.NewClasses.Count > 0) t.WholeClass(t.NewClasses.Dequeue());
		t.Type(c.GetTypeByMetadataName("Terraria.GameContent.ChumBucketProjectileHelper"), null);
		t.Type(c.GetTypeByMetadataName("Terraria.GameContent.SpelunkerProjectileHelper"), null);
		while (t.NewClasses.Count > 0) t.WholeClass(t.NewClasses.Dequeue());
		Facts.BeginPlay();
		t.Play(play);
		foreach (string e in t.Errors) Console.Error.WriteLine(e);
		if (t.Errors.Count > 0) return 1;
		Directory.CreateDirectory(dir);
		foreach (var f in t.StateFiles()) File.WriteAllText(Path.Combine(dir, f.Key), f.Value);
		var n = t.Counts;
		Console.WriteLine($"{n.statics} static fields, {n.classes} classes with {n.fields} fields, {n.structs} structs; {t.Left.Count} fields left out; {t.MethodCount} methods, {t.Stops.Count} stops, {t.Starting.Count} classes start, {t.Unstarted.Count} start values not translated; {t.StateFiles().Values.Sum(v => v.Count(ch => ch == '\n'))} lines");
		return 0;
	}
}
