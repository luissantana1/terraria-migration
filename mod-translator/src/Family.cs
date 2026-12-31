// Classes of the mod that build on another of its classes. All of one family are one type in Rust, which holds the variables of every one of them and
// knows which class it is; a method that another class puts its own in the place of is chosen by that when it is called.
using System; using System.Collections.Generic; using System.Linq; using System.Text;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	Dictionary<INamedTypeSymbol, List<INamedTypeSymbol>> families;
	INamedTypeSymbol Oldest(INamedTypeSymbol t) { if (t.TypeKind == TypeKind.Interface) return t; if (AtTile(t)) return AtTiles; while (t.BaseType is { DeclaringSyntaxReferences.Length: > 0 } b) t = b; return Faces.GetValueOrDefault(t) ?? t; }
	Dictionary<INamedTypeSymbol, INamedTypeSymbol> faces;
	/// An interface of the mod is the oldest of a family where only plain classes of the mod have it, and no other such interface.
	Dictionary<INamedTypeSymbol, INamedTypeSymbol> Faces
	{
		get
		{
			if (faces != null) return faces; faces = new(SymbolEqualityComparer.Default); var by = new Dictionary<INamedTypeSymbol, List<INamedTypeSymbol>>(SymbolEqualityComparer.Default);
			void In(INamespaceOrTypeSymbol n) { foreach (var x in n.GetMembers().OfType<INamespaceOrTypeSymbol>()) { if (x is INamedTypeSymbol { TypeKind: TypeKind.Class or TypeKind.Struct } c) foreach (var i in c.AllInterfaces) if (i is { IsGenericType: false, DeclaringSyntaxReferences.Length: > 0 }) { if (!by.TryGetValue(i, out var l)) by[i] = l = new(); l.Add(c); } In(x); } }
			In(C.Assembly.GlobalNamespace); INamedTypeSymbol Root(INamedTypeSymbol t) { while (t.BaseType is { DeclaringSyntaxReferences.Length: > 0 } b) t = b; return t; }
			var good = by.Where(x => x.Value.All(c => c is { TypeKind: TypeKind.Class, IsGenericType: false } && Kind(c) == null && Kind(Root(c)) == null) && !x.Key.GetMembers().OfType<IMethodSymbol>().Any(m => m.IsGenericMethod || m.Name == "ApplyTweak")).ToList();
			foreach (var (i, all) in good) if (all.All(c => c.AllInterfaces.Count(y => good.Any(g => SymbolEqualityComparer.Default.Equals(g.Key, y))) == 1)) foreach (var r in all.Select(Root)) faces[r] = i; return faces;
		}
	}
	/// All classes of its family, the same order in every run; null: it stands alone.
	List<INamedTypeSymbol> Family(ITypeSymbol of)
	{
		if (of is not INamedTypeSymbol { TypeKind: TypeKind.Class or TypeKind.Interface } t || t.DeclaringSyntaxReferences.Length == 0 && !AtTile(t) || Kind(t) != null) return null;
		if (families == null)
		{
			families = new(SymbolEqualityComparer.Default); void In(INamespaceOrTypeSymbol n) { foreach (var x in n.GetMembers().OfType<INamespaceOrTypeSymbol>()) { if (x is INamedTypeSymbol { TypeKind: TypeKind.Class, IsStatic: false, IsGenericType: false, DeclaringSyntaxReferences.Length: > 0 } c && Kind(c) == null && Oldest(c) is { IsGenericType: false } o) { if (!families.TryGetValue(o, out var l)) families[o] = l = new(); l.Add(c); } In(x); } }
			In(C.Assembly.GlobalNamespace); foreach (var k in families.Keys.ToList()) if (families[k].Count < 2 && k.TypeKind != TypeKind.Interface && !AtTile(k) && !Several(k)) families.Remove(k); else families[k] = families[k].OrderBy(c => c.ToDisplayString(), StringComparer.Ordinal).ToList();
		}
		return families.GetValueOrDefault(Oldest(t));
	}
	int Number1(INamedTypeSymbol t) => Family(t).FindIndex(c => SymbolEqualityComparer.Default.Equals(c, t)) + 1;
	/// The numbers of a class and of all that build on it.
	string Numbers(ITypeSymbol t) => "[" + string.Join(", ", Family(t).Where(c => Derives(c, (INamedTypeSymbol)t)).Select(Number1)) + "]";
	bool Related(ITypeSymbol a, ITypeSymbol b) => Family(a) is { } f && ReferenceEquals(f, Family(b));

	/// Where a variable of a class lies: those of two classes that have nothing to do with each other may share a place.
	readonly Dictionary<ISymbol, string> laid = new(SymbolEqualityComparer.Default);
	string PlaceOf(ISymbol m) => laid.GetValueOrDefault(m) ?? Id("f_" + m.Name);
	/// The variables of the whole family; those of a kind that is not known are left out one by one.
	List<(string N, string T)> Shared(List<INamedTypeSymbol> all)
	{
		var f = new List<(string N, string T)>(); foreach (var c in all.OrderBy(Depth)) foreach (var m in Members(c))
			try
			{
				string type = Type(TypeOf(m), null), n = Id("f_" + m.Name); bool Above(string at) { for (var b = c.BaseType; b != null; b = b.BaseType) if (Members(b).Any(x => PlaceOf(x) == at)) return true; return false; }
				for (int i = 2; f.Any(x => x.N == n && x.T != type) || Above(n); i++) n = Id("f_" + m.Name) + i; laid[m] = n; if (!f.Any(x => x.N == n)) f.Add((n, type));
			}
			catch (Unknown e) { missing.Add(m); Report.Note(Where(m), "this variable of the class is left out: " + e.Message); }
		return f;
	}
	static int Depth(INamedTypeSymbol t) { int n = 0; for (; t.BaseType != null; t = t.BaseType) n++; return n; }

	/// A method with several bodies: which one is said by the class of who it is asked of.
	class Choice : Made { public IMethodSymbol Of; public string Head, Back, Given; public List<(int Number, INamedTypeSymbol Class, IMethodSymbol M)> All = new(); }
	readonly Dictionary<IMethodSymbol, Choice> choices = new(SymbolEqualityComparer.Default); readonly Queue<Choice> undone = new();
	static IMethodSymbol First1(IMethodSymbol m) { while (m.OverriddenMethod is { DeclaringSyntaxReferences.Length: > 0 } o) m = o; return m; }
	static bool Same1(ISymbol a, ISymbol b) => SymbolEqualityComparer.Default.Equals(a, b);
	IMethodSymbol Its(INamedTypeSymbol t, IMethodSymbol first) { if (first.ContainingType.TypeKind == TypeKind.Interface) return t.FindImplementationForInterfaceMember(first) is IMethodSymbol { DeclaringSyntaxReferences.Length: > 0 } does ? does.IsVirtual || does.IsOverride ? Its(t, First1(does)) : does : null; for (; t != null; t = t.BaseType) foreach (var m in t.GetMembers().OfType<IMethodSymbol>()) if (Same1(m, first) || m.IsOverride && Same1(First1(m), first)) return m; return null; }
	/// Null: it has only one body.
	Made BodyOf(IMethodSymbol m, IOperation at)
	{
		var first = First1(m); if (choices.TryGetValue(first, out var c)) return c; var all = Family(m.ContainingType).Where(t => !t.IsAbstract && Derives(t, first.ContainingType)).Select(t => (Number1(t), t, Its(t, first))).Where(x => x.Item3 is { IsAbstract: false }).ToList();
		if (all.Select(x => x.Item3).Distinct<IMethodSymbol>(SymbolEqualityComparer.Default).Count() == 1 && !first.IsAbstract) return null;
		if (first.IsGenericMethod) throw new Unknown(at, "a method with types as its arguments"); var ps = first.Parameters.Where(p => !Nothing(p.Type)).ToList();
		c = new Choice { Of = first, Name = "any_" + Snake(first.ContainingType.Name) + "_" + Snake(first.Name.Replace("get_", "")), All = all, Back = Type(first.ReturnType, at), Head = string.Join(", ", new[] { "me: " + Type(first.ContainingType, at) }.Concat(ps.Select((p, i) => $"a{i}_: " + (ByValue(p) ? "" : "&mut ") + Type(p.Type, at)))), Given = string.Join(", ", new[] { "me.clone()" }.Concat(ps.Select((p, i) => $"a{i}_"))) };
		for (int i = 2; !madeNames.Add(c.Name); i++) c.Name = c.Name.TrimEnd("0123456789".ToCharArray()) + i; choices[first] = c; undone.Enqueue(c); return c;
	}
	/// The bodies are translated after what asks for them: they may ask for each other.
	void Bodies() { while (undone.TryDequeue(out var c)) foreach (var (_, _, m) in c.All) Translate(m); }
	/// One whose body could not be translated does nothing; where vanilla's own code runs on a yes, it says yes.
	string Text(Choice c)
	{
		string none = c.Back == "()" ? "()" : c.Back == "bool" ? c.Of.ContainingType.TypeKind == TypeKind.Interface ? "false" : "true" : "Default::default()"; var b = new StringBuilder($"#[allow(unused_variables)]\nfn {c.Name}({c.Head}){(c.Back == "()" ? "" : " -> " + c.Back)} {{\nmatch me.class() {{\n");
		foreach (var g in c.All.GroupBy(x => x.M, SymbolEqualityComparer.Default).Cast<IGrouping<ISymbol, (int Number, INamedTypeSymbol Class, IMethodSymbol M)>>())
			if (Translate((IMethodSymbol)g.Key) is var d && Good(d)) b.Append($"{string.Join(" | ", g.Select(x => x.Number))} => {d.Name}({c.Given}),\n"); else Report.Miss(Where(g.Key), d.Error ?? "it needs something that could not be translated");
		return b.Append($"_ => {none},\n}}\n}}\n").ToString();
	}

	/// What a class of a family is made with: its blank self, then its constructor, which begins with the one it builds on.
	string Begun(IMethodSymbol c, string[] args, IOperation at, INamedTypeSymbol t)
	{
		string blank = Blank(t, Type(t, at)); return c.DeclaringSyntaxReferences.Length > 0 && !c.IsImplicitlyDeclared ? Own(c, null, new[] { blank }.Concat(args).ToArray(), at) : Before(t, at) is { } b ? $"{{ let me = {blank}; {b}me }}" : blank;
	}
	/// The constructor without arguments of what it builds on, where there is one with code.
	string Before(INamedTypeSymbol t, IOperation at)
	{
		for (var b = t.BaseType; b is { DeclaringSyntaxReferences.Length: > 0 }; b = b.BaseType) if (b.InstanceConstructors.FirstOrDefault(x => x.Parameters.Length == 0) is { IsImplicitlyDeclared: false, DeclaringSyntaxReferences.Length: > 0 } c) return $"{Own(c, null, new[] { "me.clone()" }, at)}; ";
		return null;
	}
	string FamilyConstructor(IMethodSymbol m, string name)
	{
		var t = m.ContainingType; string rust = Type(t, null), ps = string.Join(", ", new[] { "mut me: " + rust }.Concat(m.Parameters.Select(p => p.RefKind == RefKind.None ? $"mut {Id(p.Name)}: {Type(p.Type, null)}" : throw new Unknown(null, "a place given to a constructor"))));
		if (m.DeclaringSyntaxReferences[0].GetSyntax() is not ConstructorDeclarationSyntax d) throw new Unknown(null, "this kind of constructor"); if (d.DescendantNodes().OfType<ReturnStatementSyntax>().Any()) throw new Unknown(null, "it ends in several laid");
		var b = Model(d.SyntaxTree).GetOperation(d) as IConstructorBodyOperation; string first = Before(t, b); if (d.Initializer != null) first = b?.Initializer?.DescendantsAndSelf().OfType<IInvocationOperation>().FirstOrDefault() is { } i ? i.TargetMethod is { IsImplicitlyDeclared: false, DeclaringSyntaxReferences.Length: > 0 } c ? $"{Own(c, null, new[] { "me.clone()" }.Concat(i.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => E(a.Value))).ToArray(), i)}; " : first : throw new Unknown(b, "it begins with another one");
		return $"fn {name}({ps}) -> {rust} {{\n{first}{S(b?.BlockBody ?? b?.ExpressionBody)}me\n}}\n";
	}

	/// `x as T`, `x is T`, `x is T y`.
	string Cast(IOperation of, ITypeSymbol to) => $"{{ let v_ = {E(of)}; if {Numbers(to)}.contains(&v_.class()) {{ v_ }} else {{ {Empty(to, of)} }} }}";
	string IsIt(string v, ITypeSymbol to) => $"{Numbers(to)}.contains(&{v}.class())";
}
