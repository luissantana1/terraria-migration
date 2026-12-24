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
		var trees = src.AsParallel().AsOrdered().Select(p => CSharpSyntaxTree.ParseText(File.ReadAllText(p), opt, p)).ToList();
		var c = CSharpCompilation.Create("x", trees, refs.Where(File.Exists).Distinct().Select(r => MetadataReference.CreateFromFile(r)), new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true));
		var passes = File.ReadLines(a[1]).Select(l => l.Split('#')[0].Trim()).Where(l => l.Length > 0).ToList();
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
		Console.WriteLine($"{passes.Count} passes, {t.MethodCount} methods, {t.Files().Values.Sum(v => v.Count(ch => ch == '\n'))} lines");
		return 0;
	}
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

	static string CsName(INamedTypeSymbol t)
	{
		string n = t.MetadataName;
		for (var o = t.ContainingType; o != null; o = o.ContainingType) n = o.MetadataName + "+" + n;
		return t.ContainingNamespace.ToDisplayString() + "." + n;
	}

	string Module(INamedTypeSymbol t)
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
		string n = Snake(m.Name);
		var same = m.ContainingType.GetMembers().Where(o => (o is IFieldSymbol f && f.AssociatedSymbol == null || o is IPropertySymbol) && Snake(o.Name) == n).ToList();
		int i = same.FindIndex(o => SymbolEqualityComparer.Default.Equals(o, m));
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

	public string MethodName(IMethodSymbol m)
	{
		if (m.MethodKind == MethodKind.PropertyGet) return "get_" + MemberName(m.AssociatedSymbol).TrimEnd('_');
		if (m.MethodKind == MethodKind.PropertySet) return "set_" + MemberName(m.AssociatedSymbol).TrimEnd('_');
		string n = m.MethodKind == MethodKind.Constructor ? "new" : Snake(m.Name);
		bool overloaded = m.ContainingType.GetMembers().OfType<IMethodSymbol>().Count(o => o.MethodKind == m.MethodKind && (m.MethodKind == MethodKind.Constructor ? !o.IsImplicitlyDeclared : Snake(o.Name) == Snake(m.Name))) > 1;
		var ps = m.Parameters.Where(p => !Dropped(p.Type)).ToList();
		return overloaded && ps.Count > 0 ? n.TrimEnd('_') + "_" + string.Join("_", ps.Select(p => (p.RefKind == RefKind.None ? "" : "ref_") + TypeSuffix(p.Type))) : n;
	}

	// ---- types ----

	static string Full(ITypeSymbol t) => t.ToDisplayString();
	static bool IsTile(ITypeSymbol t) => t != null && Full(t) == "Terraria.Tile";
	// The progress object is part of `Gen`, and the pass configuration is not used by the translated passes: neither is a parameter in Rust.
	static bool Dropped(ITypeSymbol t) { string f = Full(t); return f == "Terraria.WorldBuilding.GenerationProgress" || f == "Terraria.IO.GameConfiguration"; }

	static string Prim(ITypeSymbol t)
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
		["ReLogic.Utilities.Vector2D"] = "Vector2D", ["Microsoft.Xna.Framework.Rectangle"] = "Rectangle", ["Microsoft.Xna.Framework.Point"] = "Point", ["Microsoft.Xna.Framework.Vector2"] = "Vector2",
	};

	static bool IsList(ITypeSymbol t) => t is INamedTypeSymbol n && n.IsGenericType && Full(n.OriginalDefinition) == "System.Collections.Generic.List<T>";
	static bool IsNullable(ITypeSymbol t) => t.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T;
	static bool IsSource(ISymbol s) => s.DeclaringSyntaxReferences.Length > 0;

	public string Type(ITypeSymbol t, SyntaxNode at)
	{
		string p = Prim(t);
		if (p != null) return p;
		if (t.SpecialType == SpecialType.System_String) return "Str";
		if (t is IArrayTypeSymbol a) { if (a.Rank != 1) throw new Unsupported(at, "an array with " + a.Rank + " dimensions"); return "Arr<" + Type(a.ElementType, at) + ">"; }
		if (IsNullable(t)) return "Option<" + Type(((INamedTypeSymbol)t).TypeArguments[0], at) + ">";
		if (IsList(t)) return "List<" + Type(((INamedTypeSymbol)t).TypeArguments[0], at) + ">";
		if (IsTile(t)) return "TileRef<'a>";
		if (ExternStructs.TryGetValue(Full(t), out string e)) return e;
		if (t is INamedTypeSymbol n && !n.IsGenericType && IsSource(n))
		{
			if (n.TypeKind == TypeKind.Struct) return Struct(n, at);
			if (n.TypeKind == TypeKind.Class && !n.IsStatic)
			{
				if (n.BaseType.SpecialType != SpecialType.System_Object) throw new Unsupported(at, "the class " + Full(n) + " has a base class");
				string m = Module(n);
				if (!_classFields.ContainsKey(m)) _classFields[m] = new SortedDictionary<string, (string, string)>(StringComparer.Ordinal);
				return "Ref<" + m + "::Object>";
			}
		}
		throw new Unsupported(at, "the type " + Full(t));
	}

	string Struct(INamedTypeSymbol n, SyntaxNode at)
	{
		string m = Module(n);
		if (_structs.ContainsKey(m)) return m + "::Struct";
		_structs[m] = "";
		var fs = n.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic && !f.IsConst).Select(f => (name: MemberName(f.AssociatedSymbol ?? f), cs: (f.AssociatedSymbol ?? f).Name, ty: Type(f.Type, at))).ToList();
		if (fs.Any(f => f.ty.Contains("'a"))) throw new Unsupported(at, "a struct that holds a tile");
		_structs[m] = "/// `" + CsName(n) + "`.\n#[derive(Clone, Copy, Default, Debug, PartialEq)]\npub struct Struct {\n" + string.Concat(fs.Select(f => $"pub {f.name}: {f.ty},\n")) + "}\ncrate::struct_val!(Struct { "
			+ string.Join(", ", fs.Select(f => f.name + " = \"" + f.cs + "\"")) + " });\n";
		return m + "::Struct";
	}

	static bool IsCopy(ITypeSymbol t) => Prim(t) != null || IsTile(t) || (t.IsValueType && !IsNullable(t)) || (IsNullable(t) && IsCopy(((INamedTypeSymbol)t).TypeArguments[0]));

	public string StaticField(ISymbol f, ITypeSymbol type, SyntaxNode at)
	{
		string ty = Type(type, at);
		if (ty.Contains("'a")) throw new Unsupported(at, "a static field that holds a tile");
		string m = Module(f.ContainingType), n = MemberName(f);
		if (!_statics.TryGetValue(m, out var d)) _statics[m] = d = new SortedDictionary<string, (string, string)>(StringComparer.Ordinal);
		d[n] = (CsName(f.ContainingType) + "." + f.Name, ty);
		return "g." + m + "." + n;
	}

	public string InstanceField(ISymbol f, ITypeSymbol type, SyntaxNode at)
	{
		string n = MemberName(f);
		if (IsTile(f.ContainingType) || f.ContainingType.IsValueType) return n;
		string ty = Type(type, at);
		if (ty.Contains("'a")) throw new Unsupported(at, "a class field that holds a tile");
		Type(f.ContainingType, at);
		_classFields[Module(f.ContainingType)][n] = (f.Name, ty);
		return n;
	}

	public static bool IsAuto(IPropertySymbol p) => p.ContainingType.GetMembers().OfType<IFieldSymbol>().Any(f => SymbolEqualityComparer.Default.Equals(f.AssociatedSymbol, p));

	/// The Rust path of a translated method; the method joins the queue.
	public string Method(IMethodSymbol m, SyntaxNode at)
	{
		m = (m.ReducedFrom ?? m).OriginalDefinition;
		if (!IsSource(m)) throw new Unsupported(at, "the library method " + m.ToDisplayString());
		if (m.IsGenericMethod || m.ContainingType.IsGenericType) throw new Unsupported(at, "the generic method " + m.ToDisplayString());
		if (m.IsVirtual || m.IsAbstract || m.IsOverride) throw new Unsupported(at, "the virtual method " + m.ToDisplayString());
		if (_seen.Add(m)) _queue.Enqueue(m);
		return Module(m.ContainingType) + "::" + MethodName(m);
	}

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
		var bodies = new Dictionary<string, AnonymousFunctionExpressionSyntax>();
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
				name = Text(tm, init.ArgumentList.Arguments[0].Expression) ?? "?" + t.Name;
				if (init.ArgumentList.Arguments.Count > 1) weight = F64(Convert.ToDouble(tm.GetConstantValue(init.ArgumentList.Arguments[1].Expression).Value ?? 0.0));
			}
			else if (args.Count == 3) weight = F64(Convert.ToDouble(sm.GetConstantValue(args[1].Expression).Value));
			if (args.Last().Expression is AnonymousFunctionExpressionSyntax f) bodies[name] = f;
			string cond = string.Join(" && ", inv.Ancestors().TakeWhile(x => x != add).OfType<IfStatementSyntax>().Reverse().Select(i => (i.Else != null && i.Else.Span.Contains(inv.Span) ? "!(" : "(") + i.Condition + ")"));
			_order.Add((name, weight ?? (weights.TryGetValue(name, out string w) ? w : "1.0"), cond));
		}
		foreach (string p in passes)
		{
			if (!bodies.TryGetValue(p, out var f)) { Errors.Add("no pass named " + p + " with a body in AddPasses"); continue; }
			string fn = "pass_" + Snake(p.Replace("&", "and").Replace(" ", ""));
			_passFns[p] = "passes::" + fn;
			Module(wg);
			if (!_modules.ContainsKey("passes")) _modules["passes"] = new SortedDictionary<string, string>(StringComparer.Ordinal);
			Try(() =>
			{
				var body = ((IAnonymousFunctionOperation)sm.GetOperation(f)).Body;
				_modules["passes"][fn] = "/// The pass \"" + p + "\" (" + Program.Place(f).Split(' ')[0] + ").\npub fn " + fn + "<'a>(g: &'a Gen) " + new Emit(this, null).Body(body) + "\n";
			});
		}
		while (_queue.Count > 0)
		{
			var s = (IMethodSymbol)_queue.Dequeue();
			Try(() => { _modules[Module(s.ContainingType)][MethodName(s)] = Function(s); MethodCount++; });
		}
	}

	/// A string constant, or a static field that is set to one where it is declared.
	static string Text(SemanticModel sm, ExpressionSyntax e)
	{
		if (sm.GetConstantValue(e).Value is string s) return s;
		if (sm.GetSymbolInfo(e).Symbol is IFieldSymbol f && f.DeclaringSyntaxReferences.Length == 1 && f.DeclaringSyntaxReferences[0].GetSyntax() is VariableDeclaratorSyntax v && v.Initializer?.Value is LiteralExpressionSyntax l) return l.Token.Value as string;
		return null;
	}

	void Try(Action a) { try { a(); } catch (Unsupported e) { if (!Errors.Contains(e.Message)) Errors.Add(e.Message); } }

	string Function(IMethodSymbol m)
	{
		if (m.DeclaringSyntaxReferences.Length != 1) throw new Unsupported(null, m.ToDisplayString() + " has " + m.DeclaringSyntaxReferences.Length + " bodies");
		var d = m.DeclaringSyntaxReferences[0].GetSyntax();
		var sm = _c.GetSemanticModel(d.SyntaxTree);
		var op = sm.GetOperation(d);
		IBlockOperation body = op is IMethodBodyOperation mb ? mb.BlockBody ?? mb.ExpressionBody : op is IConstructorBodyOperation cb ? cb.BlockBody ?? cb.ExpressionBody : op as IBlockOperation;
		if (body == null) throw new Unsupported(d, "a method without a body");
		if (op is IConstructorBodyOperation c && c.Initializer != null && m.ContainingType.IsValueType) throw new Unsupported(d, "a constructor that calls another");
		bool ctor = m.MethodKind == MethodKind.Constructor;
		if (ctor && !m.ContainingType.IsValueType) throw new Unsupported(d, "a class constructor");
		var ps = new List<string> { "g: &'a Gen" };
		string self = null;
		if (!m.IsStatic && !ctor)
		{
			string t = Type(m.ContainingType, d);
			self = IsTile(m.ContainingType) ? t : m.ContainingType.IsValueType ? "&mut " + t : "&" + t;
			ps.Add("this: " + self);
		}
		ps.AddRange(m.Parameters.Where(p => !Dropped(p.Type)).Select(p => p.RefKind == RefKind.None ? "mut " + Snake(p.Name) + ": " + Type(p.Type, d) : Snake(p.Name) + ": &mut " + Type(p.Type, d)));
		string ret = ctor ? " -> " + Type(m.ContainingType, d) : m.ReturnsVoid ? "" : " -> " + Type(m.ReturnType, d);
		string b = new Emit(this, m).Body(body);
		if (ctor) b = "{\nlet mut this = Struct::default();\n" + b.Substring(1, b.Length - 2) + "\nthis\n}";
		int lines = b.Count(ch => ch == '\n');
		return "/// `" + CsName(m.ContainingType).Replace("Terraria.", "") + "." + m.Name + "` (" + Program.Place(d).Split(' ')[0] + ").\n" + (lines < 25 ? "#[inline]\n" : "") + "pub fn " + MethodName(m) + "<'a>(" + string.Join(", ", ps) + ")" + ret + " " + b + "\n";
	}

	public static string F64(double d)
	{
		if (double.IsNaN(d)) return "f64::NAN";
		if (double.IsInfinity(d)) return d > 0 ? "f64::INFINITY" : "f64::NEG_INFINITY";
		string s = d.ToString("R", CultureInfo.InvariantCulture);
		return s.Contains('.') || s.Contains('E') ? s.Replace("E+", "e").Replace("E", "e") : s + ".0";
	}

	// ---- the files ----

	public Dictionary<string, string> Files()
	{
		const string head = "// @generated by tools/worldgen-translate from the decompiled C#. Do not edit: change the translator or its pass list and run tools/worldgen-translate/run.sh.\n";
		const string uses = "use super::*;\n\n";
		var r = new Dictionary<string, string>();
		foreach (var m in _modules)
		{
			var b = new StringBuilder(head + uses);
			if (_structs.TryGetValue(m.Key, out string st)) b.Append(st).Append('\n');
			if (_classFields.TryGetValue(m.Key, out var cf))
			{
				b.Append("/// `" + CsName(_moduleOwner[m.Key]) + "`: the fields the translated code uses.\n#[derive(Default)]\npub struct Object {\n" + string.Concat(cf.Select(f => $"pub {f.Key}: Var<{f.Value.ty}>,\n")) + "}\n");
				b.Append("impl crate::check::Fields for Object {\nfn visit(&self, f: &mut dyn FnMut(&str, &dyn crate::check::Field)) {\n" + string.Concat(cf.Select(f => $"f(\"{f.Value.cs}\", &self.{f.Key});\n")) + "}\n}\n\n");
			}
			if (_statics.TryGetValue(m.Key, out var sf))
			{
				b.Append("/// The static fields of `" + CsName(_moduleOwner[m.Key]) + "` the translated code uses.\n#[derive(Default)]\npub struct Statics {\n" + string.Concat(sf.Select(f => $"pub {f.Key}: Var<{f.Value.ty}>,\n")) + "}\n");
				b.Append("impl Statics {\npub fn visit(&self, f: &mut dyn FnMut(&str, &dyn crate::check::Field)) {\n" + string.Concat(sf.Select(f => $"f(\"{f.Value.cs}\", &self.{f.Key});\n")) + "}\n}\n\n");
			}
			foreach (var f in m.Value) b.Append(f.Value).Append('\n');
			r[m.Key + ".rs"] = b.ToString();
		}
		var p = new StringBuilder(r["passes.rs"]);
		p.Append("/// The translated pass of that name.\npub fn native(name: &str) -> Option<crate::run::PassFn> {\nSome(match name {\n" + string.Concat(_passFns.OrderBy(f => _order.FindIndex(o => o.name == f.Key)).Select(f => $"\"{f.Key}\" => {f.Value.Replace("passes::", "")},\n")) + "_ => return None,\n})\n}\n\n");
		p.Append("/// Vanilla's passes in order: name, weight in the progress bar, and the C# condition under which `AddPasses` adds it (empty: always).\npub const ORDER: &[(&str, f64, &str)] = &[\n"
			+ string.Concat(_order.Select(o => $"(\"{o.name}\", {o.weight}, \"{o.condition.Replace("\"", "\\\"")}\"),\n")) + "];\n");
		r["passes.rs"] = p.ToString();
		var g = new StringBuilder(head + "use super::*;\n\n/// The whole state of one world generation: the world, the random stream and C#'s static fields. Always shared, never `&mut` (see rt.rs).\npub struct Gen {\npub grid: Grid,\npub rand: Rand,\npub progress: Progress,\n");
		foreach (string m in _statics.Keys) g.Append($"pub {m}: {m}::Statics,\n");
		g.Append("}\n\nimpl Gen {\n/// An empty world; every static field is zero or null.\npub fn new(width: i32, height: i32) -> Gen {\nlet g = Gen {\ngrid: Grid::new(width, height),\nrand: Rand::new(0),\nprogress: Progress::default(),\n" + string.Concat(_statics.Keys.Select(m => $"{m}: Default::default(),\n"))
			+ "};\ng.main.max_tiles_x.set(width);\ng.main.max_tiles_y.set(height);\ng\n}\n/// Every static field with its C# name.\npub fn visit(&self, f: &mut dyn FnMut(&str, &dyn crate::check::Field)) {\n" + string.Concat(_statics.Keys.Select(m => $"self.{m}.visit(f);\n")) + "}\n}\n");
		r["statics.rs"] = g.ToString();
		r["mod.rs"] = head + "// The C# text decides the shape of this code, not Rust's habits.\n#![allow(unused_mut, unused_variables, unused_assignments, unused_parens, unused_imports, unused_braces, unused_labels, unused_unsafe, unreachable_code, dead_code, arithmetic_overflow)]\n#![allow(clippy::all)]\n\n"
			+ "pub use crate::progress::Progress;\npub use crate::rt::*;\npub use crate::tile::{Grid, Tile, TileData, TileRef};\npub use crate::vals::*;\npub use statics::Gen;\n\n" + string.Concat(_modules.Keys.Append("statics").OrderBy(x => x, StringComparer.Ordinal).Select(m => $"pub mod {m};\n"));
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

	public Emit(Translator t, IMethodSymbol m) { _t = t; _m = m; }

	public string Body(IBlockOperation b) => Block(b);

	static Unsupported No(IOperation op, string what = null) => new Unsupported(op.Syntax, (what ?? "the construct") + " (" + op.Kind + ")");

	// ---- statements ----

	string Block(IOperation op)
	{
		if (op is IBlockOperation b) return "{\n" + string.Concat(b.Operations.Select(Stmt)) + "}";
		return "{\n" + Stmt(op) + "}";
	}

	string Stmt(IOperation op)
	{
		switch (op)
		{
			case IBlockOperation b: return Block(b) + "\n";
			case IEmptyOperation: return "";
			case IVariableDeclarationGroupOperation g: return string.Concat(g.Declarations.SelectMany(d => d.Declarators.Select(v => Declare(v, v.Initializer ?? d.Initializer))));
			case IExpressionStatementOperation e: return Effect(e.Operation);
			case IReturnOperation r:
				if (r.ReturnedValue == null) return _m != null && _m.MethodKind == MethodKind.Constructor ? "return this;\n" : "return;\n";
				return "return " + Expr(r.ReturnedValue) + ";\n";
			case IConditionalOperation c:
				return "if " + Expr(c.Condition) + " " + Block(c.WhenTrue) + (c.WhenFalse == null ? "" : " else " + (c.WhenFalse is IConditionalOperation ? Stmt(c.WhenFalse).TrimEnd() : Block(c.WhenFalse))) + "\n";
			case IForLoopOperation f: return "{\n" + string.Concat(f.Before.Select(Stmt)) + Loop(f, f.Condition, f.Body, string.Concat(f.AtLoopBottom.Select(Stmt)), true) + "}\n";
			case IWhileLoopOperation w:
				if (w.ConditionIsUntil) throw No(op);
				return Loop(w, w.Condition, w.Body, "", w.ConditionIsTop);
			case IForEachLoopOperation e: return ForEach(e);
			case ISwitchOperation s: return Switch(s);
			case IBranchOperation b:
				if (b.BranchKind == BranchKind.GoTo || !_jumps.TryGetValue(b.Target, out var j)) throw No(op, "a goto");
				_used.Add(j.label);
				return j.jump + ";\n";
			case IThrowOperation t: return "panic!(\"" + (t.Exception?.Type?.Name ?? "rethrow") + "\");\n";
		}
		throw No(op, "the statement");
	}

	string Declare(IVariableDeclaratorOperation v, IVariableInitializerOperation init)
	{
		if (v.Symbol.IsRef) throw No(v, "a ref local");
		return "let mut " + Translator.Snake(v.Symbol.Name) + ": " + _t.Type(v.Symbol.Type, v.Syntax) + " = " + (init == null ? "Default::default()" : Expr(init.Value)) + ";\n";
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
		bool list = src.Type is INamedTypeSymbol nt && nt.IsGenericType && nt.OriginalDefinition.ToDisplayString() == "System.Collections.Generic.List<T>";
		if (!list && !(src.Type is IArrayTypeSymbol a && a.Rank == 1)) throw No(e, "foreach over " + src.Type.ToDisplayString());
		if (!(e.LoopControlVariable is IVariableDeclaratorOperation v)) throw No(e);
		int n = ++_n;
		_jumps[e.ExitLabel] = ("break 'l" + n, "'l" + n);
		_jumps[e.ContinueLabel] = ("continue 'l" + n, "'l" + n);
		string b = Block(e.Body);
		string item = list ? $"s{n}_.get(i{n}_)" : $"s{n}_.at(i{n}_ as usize).get()";
		if (!SymbolEqualityComparer.Default.Equals(v.Symbol.Type, list ? ((INamedTypeSymbol)src.Type).TypeArguments[0] : ((IArrayTypeSymbol)src.Type).ElementType)) throw No(e, "foreach with a conversion");
		return $"{{\nlet s{n}_ = {Expr(src)};\n" + (_used.Contains("'l" + n) ? $"'l{n}: " : "") + $"for i{n}_ in 0..s{n}_.{(list ? "count" : "len")}() {{\nlet mut {Translator.Snake(v.Symbol.Name)}: {_t.Type(v.Symbol.Type, e.Syntax)} = {item};\n{b.Substring(2)}\n}}\n";
	}

	string Switch(ISwitchOperation s)
	{
		int n = ++_n;
		string label = "'s" + n;
		_jumps[s.ExitLabel] = ("break " + label, label);
		var arms = new List<string>(); string dflt = "_ => {}\n";
		string ty = Translator_Prim(s.Value.Type) ?? throw No(s, "a switch on " + s.Value.Type.ToDisplayString());
		foreach (var sec in s.Cases)
		{
			var body = sec.Body.SelectMany(b => b is IBlockOperation bl && sec.Body.Length == 1 ? bl.Operations.AsEnumerable() : new[] { b }).ToList();
			if (body.Count > 0 && body.Last() is IBranchOperation br && SymbolEqualityComparer.Default.Equals(br.Target, s.ExitLabel)) body.RemoveAt(body.Count - 1);
			string text = "{\n" + string.Concat(body.Select(Stmt)) + "}\n";
			if (sec.Clauses.Any(c => c is IDefaultCaseClauseOperation)) { dflt = "_ => " + text; continue; }
			arms.Add(string.Join(" | ", sec.Clauses.Select(c =>
			{
				var v = c is ISingleValueCaseClauseOperation sv ? sv.Value : c is IPatternCaseClauseOperation pc && pc.Guard == null && pc.Pattern is IConstantPatternOperation cp ? cp.Value : throw No(c, "a case");
				return Literal(v.ConstantValue.Value, s.Value.Type, v);
			})) + " => " + text);
		}
		string m = "match " + Expr(s.Value) + " {\n" + string.Concat(arms) + dflt + "}";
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
		switch (op)
		{
			case ISimpleAssignmentOperation a: return Assign(a, false);
			case ICompoundAssignmentOperation a: return Compound(a, false);
			case IIncrementOrDecrementOperation a: return Increment(a, false);
		}
		return Expr(op) + ";\n";
	}

	// ---- places ----

	/// Something that can be read and written. Var: `Text` is an expression for a `&Var<T>`; otherwise it is a Rust place.
	sealed class Place { public string Text; public bool Var; public string Field; public Func<string> Get; public Func<string, string> Set; public bool Pure = true; public ITypeSymbol Type; }

	static bool Pure(IOperation op) => op == null || !op.DescendantsAndSelf().Any(o => o is IInvocationOperation || o is IAssignmentOperation || o is IIncrementOrDecrementOperation || o is IObjectCreationOperation || o is IArrayCreationOperation || (o is IPropertyReferenceOperation p && !Known(p)));
	static bool Known(IPropertyReferenceOperation p) => !(p.Property.DeclaringSyntaxReferences.Length > 0) || Translator.IsAuto(p.Property);

	static bool IsGenRand(IOperation op) => op is IPropertyReferenceOperation p && p.Property.ToDisplayString() == "Terraria.WorldGen.genRand" || op is IFieldReferenceOperation f && f.Field.ToDisplayString() == "Terraria.Main.rand";
	static bool IsMainTile(IOperation op) => op is IFieldReferenceOperation f && f.Field.ToDisplayString() == "Terraria.Main.tile";

	Place PlaceOf(IOperation op, bool pureUse = true)
	{
		switch (op)
		{
			case ILocalReferenceOperation l: return new Place { Text = Translator.Snake(l.Local.Name), Type = op.Type };
			case IParameterReferenceOperation p: return new Place { Text = p.Parameter.RefKind == RefKind.None ? Translator.Snake(p.Parameter.Name) : "(*" + Translator.Snake(p.Parameter.Name) + ")", Type = op.Type };
			case IInstanceReferenceOperation i when i.ReferenceKind == InstanceReferenceKind.ContainingTypeInstance: return new Place { Text = "this", Type = op.Type };
			case IFieldReferenceOperation f:
				if (IsMainTile(f)) throw No(op, "Main.tile without an index");
				return Member(f.Field, f.Field.Type, f.Instance, op);
			case IPropertyReferenceOperation p when Translator.IsAuto(p.Property): return Member(p.Property, p.Property.Type, p.Instance, op);
			case IArrayElementReferenceOperation a when a.Indices.Length == 1 && !IsMainTile(a.ArrayReference):
				bool pure = pureUse && Pure(a.Indices[0]);
				return new Place { Text = ArrayOf(a.ArrayReference, pure) + ".at((" + Expr(a.Indices[0]) + ") as usize)", Var = true, Pure = false, Type = op.Type };
		}
		return null;
	}

	Place Member(ISymbol f, ITypeSymbol type, IOperation inst, IOperation op)
	{
		if (f.IsStatic) return new Place { Text = _t.StaticField(f, type, op.Syntax), Var = true, Type = type };
		string n = _t.InstanceField(f, type, op.Syntax);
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

	/// The object whose member is used: no copy for locals.
	string Receiver(IOperation op)
	{
		var p = PlaceOf(op);
		return p != null && !p.Var ? p.Text : Expr(op);
	}

	string Load(Place p) => p.Var ? p.Text + ".get()" + (p.Field ?? "") : p.Text + (CopyType(p.Type) ? "" : ".clone()");
	static bool CopyType(ITypeSymbol t) => Translator_Prim(t) != null || t.ToDisplayString() == "Terraria.Tile" || t.IsValueType;

	string Store(Place p, string v)
	{
		if (!p.Var) return p.Text + " = " + v + ";\n";
		if (p.Field == null) return p.Text + ".set(" + v + ");\n";
		return "{\nlet v_ = &" + p.Text + ";\nlet w_ = " + v + ";\nlet mut t_ = v_.get();\nt_" + p.Field + " = w_;\nv_.set(t_);\n}\n";
	}

	string Assign(ISimpleAssignmentOperation a, bool value)
	{
		if (a.IsRef) throw No(a, "a ref assignment");
		if (a.Target is IPropertyReferenceOperation p && !Translator.IsAuto(p.Property))
		{
			if (value) throw No(a, "a property assignment used as a value");
			return SetProperty(p, a);
		}
		if (a.Target is IArrayElementReferenceOperation e && IsMainTile(e.ArrayReference))
		{
			if (value || !(a.Value is IObjectCreationOperation o && o.Arguments.Length == 0)) throw No(a, "a tile reference stored in the world");
			return "g.grid.at(" + Expr(e.Indices[0]) + ", " + Expr(e.Indices[1]) + ").set_data(TileData::default());\n";
		}
		if (a.Target is IDiscardOperation) return "let _ = " + Expr(a.Value) + ";\n";
		var t = PlaceOf(a.Target, Pure(a.Value)) ?? throw No(a.Target, "an assignment to this");
		if (!value) return Store(t, Expr(a.Value));
		return "{\nlet x_ = " + Expr(a.Value) + ";\n" + Store(t, CopyType(t.Type) ? "x_" : "x_.clone()") + "x_\n}";
	}

	string SetProperty(IPropertyReferenceOperation p, ISimpleAssignmentOperation a)
	{
		string full = p.Property.ToDisplayString();
		if (full == "Terraria.WorldBuilding.GenerationProgress.Message") return "g.progress.text(\"" + TextKey(a.Value) + "\");\n";
		if (full == "Terraria.WorldBuilding.GenerationProgress.Value") return "g.progress.set_f64(" + Expr(a.Value) + ");\n";
		if (IsListType(p.Property.ContainingType) && p.Property.IsIndexer) return ArrayOf(p.Instance, false) + ".set(" + Expr(p.Arguments[0].Value) + ", " + Expr(a.Value) + ");\n";
		if (p.Property.DeclaringSyntaxReferences.Length == 0 || p.Property.IsIndexer || p.Property.SetMethod == null) throw No(p, "setting " + full);
		return Call(p.Property.SetMethod, p.Instance, new List<(IParameterSymbol, string, bool)> { (p.Property.SetMethod.Parameters[0], Expr(a.Value), Pure(a.Value)) }, a) + ";\n";
	}

	/// The localisation key of a progress text.
	string TextKey(IOperation v)
	{
		if (v is IPropertyReferenceOperation p && p.Property.ToDisplayString() == "Terraria.Localization.LocalizedText.Value" && p.Instance is IArrayElementReferenceOperation e
			&& e.ArrayReference is IFieldReferenceOperation f && f.Field.ToDisplayString() == "Terraria.Lang.gen" && e.Indices[0].ConstantValue.HasValue) return "LegacyWorldGen." + e.Indices[0].ConstantValue.Value;
		if (v is IInvocationOperation i && i.TargetMethod.ContainingType.ToDisplayString() == "Terraria.Localization.Language" && i.TargetMethod.Name == "GetTextValue" && i.Arguments.Length == 1 && i.Arguments[0].Value.ConstantValue.HasValue) return (string)i.Arguments[0].Value.ConstantValue.Value;
		throw No(v, "a progress text");
	}

	string Compound(ICompoundAssignmentOperation a, bool value)
	{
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
		if (!t.Var) return value ? "{\n" + t.Text + " = " + calc(t.Text) + ";\n" + t.Text + "\n}" : t.Text + " = " + calc(t.Text) + ";\n";
		if (t.Pure && t.Field == null && !value) return t.Text + ".set(" + calc(t.Text + ".get()") + ");\n";
		string s = "{\nlet v_ = &" + t.Text + ";\nlet n_ = " + calc("v_.get()" + (t.Field ?? "")) + ";\n" + (t.Field == null ? "v_.set(n_);\n" : "let mut t_ = v_.get();\nt_" + t.Field + " = n_;\nv_.set(t_);\n");
		return s + (value ? "n_\n}" : "}\n");
	}

	string Increment(IIncrementOrDecrementOperation a, bool value)
	{
		if (a.OperatorMethod != null || a.IsLifted) throw No(a);
		var t = PlaceOf(a.Target) ?? throw No(a.Target, "an increment of this");
		string ty = Translator_Prim(t.Type) ?? throw No(a), one = ty[0] == 'f' ? "1.0" : "1", sign = a.Kind == OperationKind.Increment ? "+" : "-";
		if (!value) return !t.Var ? $"{t.Text} {sign}= {one};\n" : t.Pure && t.Field == null ? $"{t.Text}.set({t.Text}.get() {sign} {one});\n"
			: $"{{\nlet v_ = &{t.Text};\nlet mut t_ = v_.get();\nt_{t.Field} {sign}= {one};\nv_.set(t_);\n}}\n";
		string keep = a.IsPostfix ? "o_" : "o_ " + sign + " " + one;
		if (!t.Var) return $"{{\nlet o_ = {t.Text};\n{t.Text} = o_ {sign} {one};\n{keep}\n}}";
		return $"{{\nlet v_ = &{t.Text};\nlet mut t_ = v_.get();\nlet o_ = t_{t.Field};\nt_{t.Field} = o_ {sign} {one};\nv_.set(t_);\n{keep}\n}}";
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
			if (float.IsNaN(f) || float.IsInfinity(f)) throw No(op, "a float constant");
			string t = f.ToString("R", CultureInfo.InvariantCulture).Replace("E+", "e").Replace("E", "e");
			return Neg(t + (t.Contains('.') || t.Contains('e') ? "" : ".0") + "f32");
		}
		return Neg(Convert.ToString(v, CultureInfo.InvariantCulture) + (ty ?? throw No(op, "a constant")));
	}
	static string Neg(string s) => s.StartsWith("-") ? "(" + s + ")" : s;

	string Expr(IOperation op)
	{
		if (op.ConstantValue.HasValue && op.Type != null && !(op is IConversionOperation cv && cv.Type.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T)) return Literal(op.ConstantValue.Value, op.Type, op);
		if (IsGenRand(op)) throw No(op, "the random stream as a value");
		switch (op)
		{
			case IParenthesizedOperation p: return Expr(p.Operand);
			case IDefaultValueOperation: return "Default::default()";
			case ILiteralOperation l when !l.ConstantValue.HasValue || l.ConstantValue.Value == null: return "Default::default()";
			case IInstanceReferenceOperation i: return CopyType(i.Type) && i.Type.IsValueType ? "(*this)" : i.Type.ToDisplayString() == "Terraria.Tile" ? "this" : "this.clone()";
			case IArrayElementReferenceOperation e when IsMainTile(e.ArrayReference): return "g.grid.at(" + Expr(e.Indices[0]) + ", " + Expr(e.Indices[1]) + ")";
			case ILocalReferenceOperation or IParameterReferenceOperation or IFieldReferenceOperation or IArrayElementReferenceOperation: return Load(PlaceOf(op) ?? throw No(op));
			case IPropertyReferenceOperation p: return Property(p);
			case IUnaryOperation u: return Unary(u);
			case IBinaryOperation b: return BinaryOp(b);
			case IConversionOperation c: return Convert_(c);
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

	static bool IsListType(ITypeSymbol t) => t is INamedTypeSymbol n && n.IsGenericType && n.OriginalDefinition.ToDisplayString() == "System.Collections.Generic.List<T>";

	string Property(IPropertyReferenceOperation p)
	{
		if (Translator.IsAuto(p.Property)) return Load(PlaceOf(p));
		if (p.Instance?.Type is IArrayTypeSymbol at && at.Rank == 1 && p.Property.Name == "Length") return ArrayOf(p.Instance, true) + ".len()";
		if (IsListType(p.Property.ContainingType))
		{
			if (p.Property.Name == "Count") return ArrayOf(p.Instance, true) + ".count()";
			if (p.Property.IsIndexer) return ArrayOf(p.Instance, Pure(p.Arguments[0].Value)) + ".get(" + Expr(p.Arguments[0].Value) + ")";
		}
		if (p.Property.ContainingType.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T)
			return p.Property.Name == "HasValue" ? Expr(p.Instance) + ".is_some()" : Expr(p.Instance) + ".expect(\"InvalidOperationException\")";
		if (p.Property.DeclaringSyntaxReferences.Length == 0 && p.Property.ContainingType.IsValueType && Extern(p.Property.ContainingType) is string x)
			return p.Property.IsStatic ? x + "::" + Translator.Snake(p.Property.Name) + "()" : Expr(p.Instance) + "." + Translator.Snake(p.Property.Name) + "()";
		if (p.Property.DeclaringSyntaxReferences.Length == 0 || p.Property.IsIndexer || p.Property.GetMethod == null) throw No(p, "the property " + p.Property.ToDisplayString());
		return Call(p.Property.GetMethod, p.Instance, new List<(IParameterSymbol, string, bool)>(), p);
	}

	static string Extern(ITypeSymbol t) => t.ToDisplayString() switch { "ReLogic.Utilities.Vector2D" => "Vector2D", "Microsoft.Xna.Framework.Rectangle" => "Rectangle", "Microsoft.Xna.Framework.Point" => "Point", "Microsoft.Xna.Framework.Vector2" => "Vector2", _ => null };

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
		if (b.IsLifted) throw No(b, "an operator on nullable values");
		bool eq = b.OperatorKind == BinaryOperatorKind.Equals, ne = b.OperatorKind == BinaryOperatorKind.NotEquals;
		if ((eq || ne) && (IsNull(b.RightOperand) || IsNull(b.LeftOperand))) return (ne ? "!" : "") + Receiver(Strip(IsNull(b.RightOperand) ? b.LeftOperand : b.RightOperand)) + ".is_null()";
		if (b.OperatorMethod != null && b.OperatorMethod.ContainingType.SpecialType != SpecialType.System_String)
			return Call(b.OperatorMethod, null, new List<(IParameterSymbol, string, bool)> { (b.OperatorMethod.Parameters[0], Expr(b.LeftOperand), Pure(b.LeftOperand)), (b.OperatorMethod.Parameters[1], Expr(b.RightOperand), Pure(b.RightOperand)) }, b);
		var lt = b.LeftOperand.Type;
		if ((eq || ne) && lt.IsReferenceType && lt.SpecialType != SpecialType.System_String) return (ne ? "!" : "") + Receiver(Strip(b.LeftOperand)) + ".same(&" + Expr(Strip(b.RightOperand)) + ")";
		if ((eq || ne) && lt.SpecialType == SpecialType.System_String) return "(" + Expr(b.LeftOperand) + (eq ? " == " : " != ") + Expr(b.RightOperand) + ")";
		return Binary(b.OperatorKind, Expr(b.LeftOperand), Expr(b.RightOperand), Translator_Prim(lt) ?? throw No(b, "an operator on " + lt.ToDisplayString()), b);
	}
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
		var from = c.Operand.Type; var to = c.Type;
		if (from == null) return "Default::default()";
		if (SymbolEqualityComparer.Default.Equals(from, to)) return Expr(c.Operand);
		if (to.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T && SymbolEqualityComparer.Default.Equals(((INamedTypeSymbol)to).TypeArguments[0], from)) return "Some(" + Expr(c.Operand) + ")";
		string f = Translator_Prim(from), t = Translator_Prim(to);
		if (f != null && t != null) return Cast(Expr(c.Operand), f, t, c);
		throw No(c, "a conversion from " + from.ToDisplayString() + " to " + to.ToDisplayString());
	}

	string NewArray(IArrayCreationOperation a)
	{
		if (a.DimensionSizes.Length != 1) throw No(a, "an array with several dimensions");
		string el = _t.Type(((IArrayTypeSymbol)a.Type).ElementType, a.Syntax);
		if (a.Initializer == null) return "Arr::<" + el + ">::new(" + Expr(a.DimensionSizes[0]) + ")";
		return "Arr::<" + el + ">::from_vec(vec![" + string.Join(", ", a.Initializer.ElementValues.Select(Expr)) + "])";
	}

	string Create(IObjectCreationOperation o)
	{
		if (o.Initializer != null) throw No(o, "an object initializer");
		if (IsListType(o.Type) && o.Arguments.Length == 0) return "List::<" + _t.Type(((INamedTypeSymbol)o.Type).TypeArguments[0], o.Syntax) + ">::new()";
		if (o.Type.IsValueType)
		{
			if (o.Arguments.Length == 0) return _t.Type(o.Type, o.Syntax) + "::default()";
			return Call(o.Constructor, null, Args(o.Arguments), o);
		}
		throw No(o, "a new " + o.Type.ToDisplayString());
	}

	/// The arguments in the order C# evaluates them.
	List<(IParameterSymbol, string, bool)> Args(IEnumerable<IArgumentOperation> args)
	{
		var r = new List<(IParameterSymbol, string, bool)>();
		foreach (var a in args)
		{
			if (a.Parameter.Type.ToDisplayString() is "Terraria.WorldBuilding.GenerationProgress" or "Terraria.IO.GameConfiguration") continue;
			if (a.Parameter.RefKind == RefKind.None || a.Parameter.RefKind == RefKind.In) { r.Add((a.Parameter, Expr(a.Value), Pure(a.Value))); continue; }
			if (a.Value is IDeclarationExpressionOperation) throw No(a, "an out variable declaration");
			var p = PlaceOf(a.Value) ?? throw No(a, "a ref argument");
			if (p.Var) throw No(a, "a ref argument that is not a local variable");
			r.Add((a.Parameter, "&mut " + p.Text, true));
		}
		return r;
	}

	// Methods that ask the running game, not the world; rust/crates/trs_worldgen/src/given.rs answers for them, with the reason.
	static readonly Dictionary<string, string> Given = new Dictionary<string, string> { ["Terraria.Main.ShouldShowInvisibleBlocksAndWalls()"] = "crate::given::show_invisible_blocks_and_walls()" };

	static readonly HashSet<string> Silent = new HashSet<string> { "Terraria.Audio.SoundEngine" };

	string Invoke(IInvocationOperation i)
	{
		var m = i.TargetMethod; string cls = m.ContainingType.ToDisplayString();
		// Sounds: nobody hears them during generation, and vanilla's PlaySound does nothing on this path but look at the listener.
		if (Silent.Contains(cls)) { if (i.Arguments.Any(a => !Pure(a.Value)) || i.Parent is not IExpressionStatementOperation) throw No(i, "a sound call with effects"); return "()"; }
		if (Given.TryGetValue(m.ToDisplayString(), out string given)) return given;
		if (cls == "Terraria.WorldBuilding.GenerationProgress") return "g.progress." + _t.MethodName(m) + "(" + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
		if (cls == "Terraria.Utilities.UnifiedRandom")
		{
			if (!IsGenRand(i.Instance)) throw No(i, "a second random stream");
			return "g.rand." + _t.MethodName(m) + "(" + string.Join(", ", Args(i.Arguments).OrderBy(a => a.Item1.Ordinal).Select(a => a.Item2)) + ")";
		}
		if (cls == "System.Math" || cls == "Microsoft.Xna.Framework.MathHelper")
			return (cls == "System.Math" ? "math::" : "math_helper::") + Translator.Snake(m.Name) + (m.Name is "Abs" or "Max" or "Min" or "Sign" or "Clamp" && cls == "System.Math" ? "_" + Translator_Prim(m.Parameters[0].Type) : "") + (m.Name == "Round" && m.Parameters.Length > 1 ? "_" + m.Parameters.Length : "")
				+ "(" + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
		if (IsListType(m.ContainingType))
		{
			if (m.Name is "Add" or "Clear") return ArrayOf(i.Instance, false) + "." + Translator.Snake(m.Name) + "(" + string.Join(", ", Args(i.Arguments).Select(a => a.Item2)) + ")";
			throw No(i, "the list method " + m.Name);
		}
		return Call(m, i.Instance, Args(i.Arguments), i);
	}

	/// A call. Rust evaluates arguments left to right, as C# does; when the C# text names them in another order they are computed first.
	string Call(IMethodSymbol m, IOperation inst, List<(IParameterSymbol p, string e, bool pure)> args, IOperation at)
	{
		string pre = "", post = "";
		if (args.Zip(args.Skip(1)).Any(z => z.First.p.Ordinal > z.Second.p.Ordinal) && args.Count(a => !a.pure) > 0)
		{
			int n = ++_n;
			pre = string.Concat(args.Select((a, k) => $"let a{n}_{k} = {a.e};\n"));
			args = args.Select((a, k) => (a.p, $"a{n}_{k}", true)).ToList();
		}
		var ps = args.OrderBy(a => a.p.Ordinal).Select(a => a.e).ToList();
		string self = null;
		string ext = m.ContainingType.DeclaringSyntaxReferences.Length == 0 ? Extern(m.ContainingType) : null;
		if (!m.IsStatic && m.MethodKind != MethodKind.Constructor)
		{
			if (ext != null) self = Expr(inst);
			else if (inst.Type.ToDisplayString() == "Terraria.Tile") self = Expr(inst);
			else if (inst.Type.IsValueType)
			{
				var p = PlaceOf(inst);
				if (p != null && !p.Var) self = p.Text == "this" ? "this" : "&mut " + p.Text;
				else if (p != null && _t.Mutates(m))
				{
					pre += "let v_ = &" + p.Text + ";\nlet mut t_ = v_.get();\n"; self = "&mut t_" + (p.Field ?? ""); post = "v_.set(t_);\n";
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
			if (self != null) ps.Insert(0, self);
			ps.Insert(0, "g");
			call = _t.Method(m, at.Syntax) + "(" + string.Join(", ", ps) + ")";
		}
		if (post != "") return "{\n" + pre + "let r_ = " + call + ";\n" + post + "r_\n}";
		return pre == "" ? call : "{\n" + pre + call + "\n}";
	}
}
