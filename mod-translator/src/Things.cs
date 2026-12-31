// What a mod asks of its own classes by reflection (`typeof`, `GetType`, `Activator.CreateInstance`), the things that stand at tiles (`ModTileEntity`), what they
// write down (`TagCompound`), items that lie nowhere (`new Item()`), clocks, and what its windows ask of vanilla's. `rt/src/things.rs` is what it writes for.
using System; using System.Collections.Generic; using System.Linq; using System.Text; using System.Text.RegularExpressions;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	// ---- Classes as values

	readonly List<ITypeSymbol> kinds1 = new();
	int KindNo(ITypeSymbol t) { t = Meant(t); int n = kinds1.FindIndex(k => SymbolEqualityComparer.Default.Equals(k, t)); if (n < 0) { kinds1.Add(t); n = kinds1.Count - 1; } return n + 1; }
	/// Classes built on `ModType` of which the mod makes several itself (`Activator.CreateInstance(type) as X`): they are objects like any other, not the one there is.
	static readonly HashSet<ITypeSymbol> several = new(SymbolEqualityComparer.Default);
	static bool Several(ITypeSymbol t) { for (; t != null; t = t.BaseType) if (several.Contains(t)) return true; return false; }
	void FindSeveral()
	{
		several.Clear();
		foreach (var tree in C.SyntaxTrees) foreach (var i in tree.GetRoot().DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i => i.Expression.ToString() == "Activator.CreateInstance"))
			if ((i.Parent is BinaryExpressionSyntax { RawKind: (int)SyntaxKind.AsExpression } a ? a.Right : i.Parent is CastExpressionSyntax c ? c.Type : null) is { } to && Model(tree).GetTypeInfo(to).Type is INamedTypeSymbol { DeclaringSyntaxReferences.Length: > 0 } t && Kind(t) == "ModType") several.Add(t);
	}
	/// Classes of one kind that differ only in what they are of (`Cooldown<T> : Cooldown`): the object keeps the number of that.
	static bool OnlyOf(ITypeSymbol t) => t is INamedTypeSymbol { IsGenericType: true, TypeArguments.Length: 1, DeclaringSyntaxReferences.Length: > 0, BaseType: { IsGenericType: false, DeclaringSyntaxReferences.Length: > 0 } } n && !Members(n.OriginalDefinition).Any() && n.OriginalDefinition.GetMembers().All(m => m is IMethodSymbol { MethodKind: MethodKind.Constructor });
	HashSet<ITypeSymbol> hasOf; bool HasOf(INamedTypeSymbol t)
	{
		if (hasOf == null) { hasOf = new(SymbolEqualityComparer.Default); void In(INamespaceOrTypeSymbol n) { foreach (var x in n.GetMembers().OfType<INamespaceOrTypeSymbol>()) { if (x is INamedTypeSymbol c && OnlyOf(c)) hasOf.Add(c.BaseType); In(x); } } In(C.Assembly.GlobalNamespace); } return hasOf.Contains(t);
	}
	List<INamedTypeSymbol> all9; IEnumerable<INamedTypeSymbol> AllClasses(Func<INamedTypeSymbol, bool> which)
	{
		if (all9 == null) { all9 = new(); void In(INamespaceOrTypeSymbol n) { foreach (var x in n.GetMembers().OfType<INamespaceOrTypeSymbol>()) { if (x is INamedTypeSymbol { TypeKind: TypeKind.Class, IsStatic: false } c) all9.Add(c); In(x); } } In(C.Assembly.GlobalNamespace); all9 = all9.OrderBy(c => c.ToDisplayString(), StringComparer.Ordinal).ToList(); } return all9.Where(which);
	}
	/// A function of our own that stands beside those of the mod; `of`: whose it is. Its name.
	readonly Dictionary<(string, string), Made> helpers = new();
	string Helper(string name, ITypeSymbol of, IOperation at, Func<string, string> text)
	{
		string key = of?.ToDisplayString() ?? ""; if (!helpers.TryGetValue((name, key), out var d))
		{
			d = helpers[(name, key)] = new Made { Name = name + (of == null ? "" : "_" + Snake(of.Name)) }; while (!madeNames.Add(d.Name)) d.Name += "_"; var (was, self0, concrete0, leave0, meant0) = (now, self, concrete, leave, meant); (now, self, concrete, leave) = (d, null, null, null);
			try { if (Refused.TryGetValue(d.Name, out string why)) throw new Unknown(null, "its Rust does not hold: " + why); d.Text = text(d.Name); } catch (Unknown e) { d.Error = e.Message; } finally { (now, self, concrete, leave, meant) = (was, self0, concrete0, leave0, meant0); }
		}
		if (d.Error != null) throw new Unknown(at, d.Error); now?.Needs.Add(d); return d.Name;
	}
	/// One arm for each class that can be written; the others are reported.
	string Arms(IEnumerable<INamedTypeSymbol> all, Func<INamedTypeSymbol, string> number, Func<INamedTypeSymbol, string> line, string what)
	{
		var b = new StringBuilder(); foreach (var t in all)
		{
			var needs = new HashSet<Made>(now.Needs); try { string one = line(t); if (one != null) b.Append($"{number(t)} => {one},\n"); } catch (Unknown e) { now.Needs = needs; Report.Miss(t.Name, what + ": " + e.Message); }
		}
		return b.ToString();
	}
	/// A method given by its name: `typeof(X).GetMethod("Name", …)`.
	IMethodSymbol ByName(IOperation o) => Bare(FromLocal(o)) is IInvocationOperation { TargetMethod: { Name: "GetMethod", ContainingType.Name: "Type" }, Instance: { } on } i && Bare(on) is ITypeOfOperation { TypeOperand: INamedTypeSymbol t } && i.Arguments.First(a => a.Parameter.Ordinal == 0).Value.ConstantValue.Value is string n && t.GetMembers(n).OfType<IMethodSymbol>().ToList() is { Count: 1 } all ? all[0] : null;
	static IOperation[] Told1(IOperation o) => Bare(o) is IArrayCreationOperation { Initializer: { } i } ? i.ElementValues.ToArray() : null;
	static bool OfSystem(ITypeSymbol t, string name) => t?.Name == name && t.ContainingNamespace?.ToDisplayString() is "System" or "System.Reflection" or "System.Diagnostics";

	string Reflected(IOperation o)
	{
		switch (o)
		{
			case ITypeOfOperation t: return $"Kin({KindNo(t.TypeOperand)})";
			case IArrayElementReferenceOperation { Indices.Length: 1, ArrayReference: IPropertyReferenceOperation { Property.Name: "GenericTypeArguments", Instance: { } kind } } when Bare(kind) is IInvocationOperation { TargetMethod.Name: "GetType", Instance: { Type: INamedTypeSymbol whose } whose1 } && HasOf(whose): return $"Kin({E(whose1)}.of())";
			case IConversionOperation { Type: INamedTypeSymbol to } c when c.Operand is IInvocationOperation { TargetMethod: { Name: "CreateInstance", ContainingType.Name: "Activator" } } i && IsOwn(Meant(to)):
			{
				to = (INamedTypeSymbol)Meant(to); var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToArray(); if (!OfSystem(a[0].Type, "Type") || a.Length > 2) throw new Unknown(o, "an object made so"); bool with = a.Length == 2 && !(Bare(a[1]) is IArrayCreationOperation { Initializer.ElementValues.Length: 0 });
				string rust = Type(to, o), f = Helper(with ? "made_with" : "made_one", to, o, n => $"fn {n}(kind: Kin{(with ? ", with: List<Str>" : "")}) -> {rust} {{\nmatch kind.0 {{\n" + Arms(AllClasses(t => !t.IsAbstract && !t.IsGenericType && Derives(t, to)), t => KindNo(t).ToString(), t =>
				{
					string One(IMethodSymbol k, params string[] g) => Begun(k, g, o, t); var none = t.InstanceConstructors.FirstOrDefault(k => k.Parameters.Length == 0); var said = with ? t.InstanceConstructors.FirstOrDefault(k => k.Parameters.Length == 1 && k.Parameters[0].Type.SpecialType == SpecialType.System_String) : null;
					return said == null ? One(none ?? throw new Unknown(null, "it cannot be made without anything")) : $"if with.count() == 1 {{ {One(said, "with.at(0)")} }} else {{ {(none == null ? $"<{rust} as Nul>::null()" : One(none))} }}";
				}, "one of it is not made") + $"_ => <{rust} as Nul>::null(),\n}}\n}}\n");
				return $"{f}({E(a[0])}{(with ? ", " + E(a[1]) : "")})";
			}
			case IConversionOperation { Type.SpecialType: SpecialType.System_String } c when Bare(c.Operand) is IInvocationOperation { TargetMethod: { Name: "GetValue", ContainingType.Name: "PropertyInfo" }, Instance: { } prop } && Bare(prop) is IInvocationOperation { TargetMethod.Name: "GetProperty", Instance: { } kind1 } p && p.Arguments.First(x => x.Parameter.Ordinal == 0).Value.ConstantValue.Value is string name:
			{
				IPropertySymbol Its(INamedTypeSymbol t) { for (; t != null; t = t.BaseType) if (t.GetMembers(name).OfType<IPropertySymbol>().FirstOrDefault() is { } q) return q; return null; }
				return Helper("its_" + Snake(name), null, o, n => $"fn {n}(kind: Kin) -> Str {{\nmatch kind.0 {{\n" + Arms(AllClasses(t => !t.IsGenericType && Several(t) && Its(t) is { IsStatic: true, Type.SpecialType: SpecialType.System_String, GetMethod: not null } && t.GetMembers(name).Any()), t => KindNo(t).ToString(), t => Auto(Its(t)) ? throw new Unknown(null, "a variable") : Own(Its(t).GetMethod, null, Array.Empty<string>(), o), "its " + name) + "_ => Str::null(),\n}\n}\n") + $"({E(kind1)})";
			}
			case IInvocationOperation { TargetMethod: { Name: "Invoke", ContainingType.Name: "MethodBase" }, Instance: { } made1 } i when Bare(made1) is IInvocationOperation { TargetMethod.Name: "MakeGenericMethod", Instance: { } method } g && ByName(method) is { IsStatic: true, TypeParameters.Length: 1 } its && Told1(i.Arguments.First(x => x.Parameter.Ordinal == 1).Value) is { } given1 && given1.Length == its.Parameters.Length:
			{
				var of = Told1(g.Arguments[0].Value)?.FirstOrDefault() ?? throw new Unknown(o, "a method of a kind that is not known"); string ps = string.Join(", ", its.Parameters.Select((p, n) => $"a{n}_: {Type(p.Type, o)}"));
				string f = Helper("each_" + Snake(its.Name), its.ContainingType, o, n => $"fn {n}(kind: Kin, {ps}) {{\nmatch kind.0 {{\n" + Arms(AllClasses(t => !t.IsAbstract && !t.IsGenericType && its.TypeParameters[0].ConstraintTypes.OfType<INamedTypeSymbol>().All(k => Derives(t, k))), t => KindNo(t).ToString(), t => $"{{ {Own(its.Construct(t), null, its.Parameters.Select((_, n1) => $"a{n1}_.clone()").ToArray(), o)}; }}", "it is not registered") + "_ => {}\n}\n}\n"); return $"{f}({string.Join(", ", new[] { E(of) }.Concat(given1.Select(x => E(Unboxed(x)))))})";
			}
			case IInvocationOperation { TargetMethod: { Name: "GetType", Parameters.Length: 0 }, Instance: { Type: { } type0 } on1 }:
			{
				var type1 = Meant(type0); if (Sole(type1)) return $"(match ({E(on1)}).0 {{ {string.Concat(Soles.Select((s, n) => (s, n)).Where(s => Derives(s.s, (INamedTypeSymbol)type1)).Select(s => $"{s.n} => Kin({KindNo(s.s)}), "))}_ => Kin(0) }})";
				if (Family(type1) is { } kin) return $"(match ({E(on1)}).class() {{ {string.Concat(kin.Where(t => !t.IsAbstract && Derives(t, (INamedTypeSymbol)type1)).Select(t => $"{Number1(t)} => Kin({KindNo(t)}), "))}_ => Kin(0) }})"; return IsOwn(type1) ? $"Kin({KindNo(type1)})" : throw new Unknown(o, "the class of it");
			}
			case IInvocationOperation { TargetMethod: { Name: "GetContent", ContainingType.Name: "ModContent", TypeArguments: { Length: 1 } sort } }:
			{
				var type2 = (INamedTypeSymbol)Meant(sort[0]); if (Sole(type2)) return $"List::of(vec![{string.Join(", ", Soles.Select((s, n) => (s, n)).Where(s => Derives(s.s, type2)).Select(s => $"Sole({s.n})"))}])"; if (!Several(type2)) throw new Unknown(o, "all there are of " + type2.Name);
				string rust = Type(type2, o); return $"List::of(vec![{string.Join(", ", Family(type2).Where(t => !t.IsAbstract && Derives(t, type2)).Select(t => $"{rust}::made_as({Number1(t)})"))}])";
			}
			case IPropertyReferenceOperation { Property: { Name: "FullName" or "Name", ContainingType.Name: "ModType", DeclaringSyntaxReferences.Length: 0 }, Instance: { Type: { } type3 } on3 } n3 when Several(Meant(type3)): return $"Str::of(match ({E(on3)}).class() {{ {string.Concat(Family(Meant(type3)).Where(t => !t.IsAbstract).Select(t => $"{Number1(t)} => {Table.Text((n3.Property.Name == "FullName" ? Mod.Name + "/" : "") + t.Name)}, "))}_ => \"\" }})";
			// What tModLoader finds a class by: here its number does.
			case IInvocationOperation { TargetMethod: { Name: "Register", ContainingType.Name: "ModTypeLookup" } }: return "()";
		}
		return null;
	}

	// ---- Things at tiles

	INamedTypeSymbol atTiles; INamedTypeSymbol AtTiles => atTiles ??= C.GetTypeByMetadataName("Terraria.DataStructures.TileEntity");
	static bool AtTile(ITypeSymbol t) { for (; t != null; t = t.BaseType) if (t.Name is "ModTileEntity" or "TileEntity" && t.ContainingNamespace?.ToDisplayString() is "Terraria.ModLoader" or "Terraria.DataStructures") return true; return false; }
	/// The variables all of them have.
	void Common9(List<(string N, string T)> f) { f.Add(("f_ID", "i32")); f.Add(("f_Position", "Pt")); f.Add(("f_type", "u8")); }
	bool standing; string Standing(bool byPlace)
	{
		string rust = Type(AtTiles, null); standing = true; statics["AT_TILES"] = $"thread_local! {{ static AT_TILES: Store<Dict<i32, {rust}>> = Store::new(|| Dict::new()); static AT_PLACES: Store<Dict<Pt, {rust}>> = Store::new(|| Dict::new()); }}"; return byPlace ? "AT_PLACES.with(|s_| s_.get(0))" : "AT_TILES.with(|s_| s_.get(0))";
	}
	string Blank9(IOperation at) => Helper("a_thing", null, at, n => $"fn {n}(class: i32) -> {Type(AtTiles, at)} {{\nmatch class {{\n" + Arms(Family(AtTiles).Where(t => !t.IsAbstract), t => Number1(t).ToString(), t => Begun(t.InstanceConstructors.First(k => k.Parameters.Length == 0), Array.Empty<string>(), at, t), "it cannot stand anywhere") + $"_ => <{Type(AtTiles, at)} as Nul>::null(),\n}}\n}}\n");
	string Placing(IOperation at) => Helper("put_thing", null, at, n => $"fn {n}(class: i32, x: i32, y: i32) -> i32 {{\nlet t = {Blank9(at)}(class); if t.is_null() {{ return -1 }}\nlet (all, places) = ({Standing(false)}, {Standing(true)}); let id = all.keys().all().iter().copied().max().map_or(0, |n| n + 1);\nif places.has(Pt(x, y)) {{ all.remove(places.at(Pt(x, y)).f_ID()); }}\nt.put_f_ID(id); t.put_f_Position(Pt(x, y)); t.put_f_type(class as u8); all.put(id, t.clone()); places.put(Pt(x, y), t); id\n}}\n");
	string OnIt(string method, string on, string[] args, IOperation at)
	{
		// Vanilla's own of it does nothing.
		return Helper("thing_" + Snake(method), null, at, n => { var ps = args.Select((a, i) => $"a{i}_: {a}").ToArray(); return $"#[allow(unused_variables)]\nfn {n}(me: {Type(AtTiles, at)}{string.Concat(ps.Select(p => ", " + p))}) {{\nmatch me.class() {{\n" + Arms(Family(AtTiles).Where(t => !t.IsAbstract && Own(t, method) != null), t => Number1(t).ToString(), t => { var d = Translate(Own(t, method), null); if (d.Error != null) throw new Unknown(null, d.Error); now.Needs.Add(d); return $"{{ {d.Name}(me.clone(){string.Concat(args.Select((_, i) => $", a{i}_.clone()"))}); }}"; }, method) + "_ => {}\n}\n}\n"; });
	}
	string Ending(IOperation at) => Helper("end_thing", null, at, n => $"fn {n}(class: i32, x: i32, y: i32) {{\nlet (all, places) = ({Standing(false)}, {Standing(true)}); if !places.has(Pt(x, y)) {{ return }} let t = places.at(Pt(x, y)); if t.class() != class {{ return }}\n{OnIt("OnKill", "t", Array.Empty<string>(), at)}(t.clone()); all.remove(t.f_ID()); places.remove(Pt(x, y));\n}}\n");
	/// One of a building, which the port puts down with nothing at it: it begins when somebody asks for it.
	string Waking(IOperation at) => Helper("wake_thing", null, at, n => $"fn {n}(class: i32, x: i32, y: i32) {{\nif {Standing(true)}.has(Pt(x, y)) {{ return }} let kind = Tile::at(x, y).whole(tile::KIND); if of_world(world::SIDE) == 1.0 {{ return }} let me = {Blank9(at)}(class); if me.is_null() {{ return }}\nfor (i, j) in (0..12).flat_map(|j| (0..12).map(move |i| (x - i, y - j))) {{ let t = Tile::at(i, j); if t.is(tile::HAS) && t.whole(tile::KIND) == kind && {Stands(at)}(me.clone(), i, j) {{ if !{Standing(true)}.has(Pt(i, j)) {{ {Placing(at)}(class, i, j); }} return }} }}\n}}\n");
	string Stands(IOperation at) => Helper("stands", null, at, n => $"fn {n}(me: {Type(AtTiles, at)}, x: i32, y: i32) -> bool {{\nmatch me.class() {{\n" + Arms(Family(AtTiles).Where(t => !t.IsAbstract), t => Number1(t).ToString(), t => { var d = Translate(Own(t, "IsTileValidForEntity") ?? throw new Unknown(null, "it does not say where"), null); if (d.Error != null) throw new Unknown(null, d.Error); now.Needs.Add(d); return $"{d.Name}(me.clone(), x, y)"; }, "where it stands") + "_ => false,\n}\n}\n");
	/// Which of them a kind of tile puts down with itself.
	INamedTypeSymbol StandsAt(INamedTypeSymbol t) { for (; t is { DeclaringSyntaxReferences.Length: > 0 }; t = t.BaseType) if (t.GetMembers("SetStaticDefaults").OfType<IMethodSymbol>().FirstOrDefault() is { } m && Body(m) is { } b && b.Descendants().OfType<IInvocationOperation>().FirstOrDefault(i => i.TargetMethod is { Name: "GetInstance", ContainingType.Name: "ModContent", TypeArguments.Length: 1 } g && AtTile(g.TypeArguments[0])) is { } i1) return (INamedTypeSymbol)i1.TargetMethod.TypeArguments[0]; return null; }
	bool WithThing(INamedTypeSymbol tile, out int number) { number = 0; if (RunsBoth || StandsAt(tile) is not { IsAbstract: false } t || Family(t) == null) return false; number = Number1(t); return true; }
	/// The lines of `world_tick`, `world_save` and of coming into a world.
	void AtTilesLast(Action<string, string> put)
	{
		if (!standing) return; var needs = now = new Made(); string rust, tick, save, load, blank, stands;
		try { rust = Type(AtTiles, null); tick = OnIt("Update", null, Array.Empty<string>(), null); save = OnIt("SaveData", null, new[] { "Tag" }, null); load = OnIt("LoadData", null, new[] { "Tag" }, null); blank = Blank9(null); stands = Stands(null); } catch (Unknown e) { Report.Miss("the things at tiles", e.Message); return; } finally { now = null; }
		if (!Good(needs)) { Report.Miss("the things at tiles", "they need something that could not be translated"); return; }
		string all = Standing(false), places = Standing(true); var kin = Family(AtTiles).Where(t => !t.IsAbstract).ToList(); string names = string.Join(", ", kin.Select(t => $"({Number1(t)}, {Table.Text(t.Name)})"));
		statics["OF_TILES"] = $"static OF_TILES: &[(i32, &str)] = &[{names}];\nfn keep_things() {{\nlet all = List::<Tag>::new(); for t in {all}.values().all() {{ let g = Tag::new(); {save}(t.clone(), g.clone()); let w = Tag::new(); w.put(\"of\", Str::of(OF_TILES.iter().find(|n| n.0 == t.class()).map_or(\"\", |n| n.1))); w.put(\"id\", t.f_ID()); w.put(\"x\", t.f_Position().0); w.put(\"y\", t.f_Position().1); w.put(\"has\", g); all.add(w); }}\nlet w = Tag::new(); w.put(\"all\", all); keep_text(Player(-1), \"things\", &w.told());\n}}\n"
			+ $"fn find_things() {{\nlet (all, places) = ({all}, {places}); all.clear(); places.clear();\nfor w in Tag::read(&kept_text(Player(-1), \"things\")).get::<List<Tag>>(\"all\").all() {{ let of = w.get::<Str>(\"of\"); let Some(n) = OF_TILES.iter().find(|n| of == Str::of(n.1)) else {{ continue }}; let t = {blank}(n.0); if t.is_null() {{ continue }} let (at, id) = (Pt(w.get(\"x\"), w.get(\"y\")), w.get::<i32>(\"id\"));\nif !{stands}(t.clone(), at.0, at.1) {{ continue }} t.put_f_ID(id); t.put_f_Position(at); t.put_f_type(n.0 as u8); {load}(t.clone(), w.get(\"has\")); all.put(id, t.clone()); places.put(at, t); }}\n}}";
		loads.Insert(0, "find_things();"); world.Add($"if of_world(world::SIDE) != 1.0 {{ for t in {all}.values().all() {{ {tick}(t); }} }}"); put("world_save()", "keep_things();"); Report.Note("the things at tiles", "with several players each computer has its own: what is put into one is not told to the others");
	}

	// ---- What is asked of these and of vanilla's windows

	string ThingType(ITypeSymbol t, IOperation at)
	{
		if (AtTile(t)) return OwnType((INamedTypeSymbol)t); if (t is INamedTypeSymbol { IsTupleType: true } pair && pair.TupleElements.Length is >= 2 and <= 12) return $"({string.Join(", ", pair.TupleElements.Select(x => Type(x.Type, at)))})"; if (OfSystem(t, "Type")) return "Kin"; if (t.Name == "TileObjectData") return "Plan"; if (OfSystem(t, "TimeSpan")) return "Time"; if (OfSystem(t, "Stopwatch")) return "Watch"; if (t.Name == "MouseState") return "The"; if (t.Name == "TagCompound" && t.ContainingNamespace?.ToDisplayString() == "Terraria.ModLoader.IO") return "Tag"; if (OnlyOf(t)) return Type(t.BaseType, at);
		if (t is INamedTypeSymbol { Name: "Enumerator", ContainingType: { Name: "Dictionary" or "List" or "HashSet", TypeArguments: var of } }) return of.Length == 2 ? $"Turn<({Type(of[0], at)}, {Type(of[1], at)})>" : $"Turn<{Type(of[0], at)}>"; return null;
	}
	static bool Main1(ISymbol m, string name) => m.Name == name && m.ContainingType.Name == "Main" && m.ContainingNamespace?.ToDisplayString() == "Terraria";
	/// null: nothing of this kind.
	string ThingValue(IOperation o)
	{
		if (Reflected(o) is { } r) return r;
		switch (o)
		{
			case IConversionOperation { Type.SpecialType: SpecialType.System_Object, Operand: { Type.SpecialType: SpecialType.System_String } text }: return E(text);
			case IConversionOperation { Type: { } to, Operand: { Type: { } from } on } c when c.OperatorMethod == null && to is INamedTypeSymbol && AtTile(to) && AtTile(from) && !SymbolEqualityComparer.Default.Equals(to, from): return c.IsTryCast ? Cast(on, to) : E(on);
			case IObjectCreationOperation { Type: { } made0 } n0 when OnlyOf(made0): return $"{{ let n_ = {OnBaseOf(n0)}; n_.of_is({KindNo(((INamedTypeSymbol)made0).TypeArguments[0])}); n_ }}";
			case IObjectCreationOperation { Type: { } made1 } n1 when Thing(made1) == "Item" && n1.Arguments.All(a => a.ArgumentKind == ArgumentKind.DefaultValue): return n1.Parent is IFieldInitializerOperation or IPropertyInitializerOperation || inside == null || now == null || forming.Count > 0 ? "loose_item()" : "passing_item()";
			case IObjectCreationOperation { Type: { } made2 } n2 when OfSystem(made2, "Stopwatch"): return "Watch::new()"; case IObjectCreationOperation { Type: { } made3 } n3 when OfSystem(made3, "TimeSpan"): { var a = n3.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => E(x.Value)).ToArray(); return a.Length == 0 ? "Time(0)" : a.Length == 1 ? $"Time({a[0]})" : a.Length == 3 ? $"Time::of(0, {a[0]}, {a[1]}, {a[2]}, 0)" : a.Length >= 4 ? $"Time::of({string.Join(", ", a.Take(4))}, {(a.Length > 4 ? a[4] : "0")})" : throw new Unknown(o, "this time"); }
			case IObjectCreationOperation { Type.Name: "TagCompound" } n4: return "{ let n_ = Tag::new(); " + string.Concat((n4.Initializer?.Initializers ?? System.Collections.Immutable.ImmutableArray<IOperation>.Empty).Select(x => x is IInvocationOperation { Arguments: { Length: 2 } p } ? $"n_.put({E(p[0].Value)}.or_empty(), {E(Unboxed(p[1].Value))}); " : x is ISimpleAssignmentOperation { Target: IPropertyReferenceOperation { Arguments: { Length: 1 } k }, Value: { } v } ? $"n_.put({E(k[0].Value)}.or_empty(), {E(Unboxed(v))}); " : throw new Unknown(x, "this in what is written down"))) + "n_ }";
			case IConversionOperation { Type.SpecialType: SpecialType.System_Object, Parent: ISimpleAssignmentOperation { Target: IPropertyReferenceOperation { Property.IsIndexer: true, Instance.Type.Name: "TagCompound" } } } boxed: return E(Unboxed(boxed.Operand));
			case IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals, LeftOperand: { } left9 } none9 when Nothing(none9.RightOperand) && Bare(left9) is IMemberReferenceOperation { Member: { Name: "equippedWings", ContainingType.Name: "Player" }, Instance: { } flier }: return $"(({E(flier)}).whole(player::WINGS_LOGIC) {(none9.OperatorKind == BinaryOperatorKind.Equals ? "<=" : ">")} 0)";
			case IMemberReferenceOperation { Member: { Name: "mouseItem" } mouse9 } when Main1(mouse9, "mouseItem"): return "pointer_item()";
			case IPropertyReferenceOperation { Property: { Name: "Item", ContainingType.Name: "ModItem" }, Instance: { } sample } when Bare(sample) is IInvocationOperation { TargetMethod: { Name: "GetModItem" or "GetItem", ContainingType.Name: "ModContent" or "ItemLoader" } } its9: return $"{{ let i_ = passing_item(); becomes(i_, {E(its9.Arguments[0].Value)}); i_ }}";
			case IPropertyReferenceOperation { Property: { ContainingType.Name: "TileObjectData" } plan9, Instance: { } of9 }: return plan9.Name switch { "Width" => $"({E(of9)}).0", "Height" => $"({E(of9)}).1", "CoordinatePadding" => "2", "CoordinateFullWidth" => $"(({E(of9)}).0 * 18)", "CoordinateFullHeight" => $"(({E(of9)}).1 * 18)", _ => null };
			case ITupleOperation { Elements.Length: >= 2 } tuple when tuple.Type is INamedTypeSymbol { IsTupleType: true } its1: return $"({string.Join(", ", tuple.Elements.Select((x, n) => Fits(x, its1.TupleElements[n].Type)))})";
			case IFieldReferenceOperation { Field: { ContainingType.IsTupleType: true } part, Instance: { } of1 }: return $"({E(of1)}).{PartOf(part)}.clone()";
			case IDeconstructionAssignmentOperation { Target: ITupleOperation to1, Value: { } from1 } when from1.Type is INamedTypeSymbol { IsTupleType: true } && to1.Elements.All(x => x is IDiscardOperation or ILocalReferenceOperation or IMemberReferenceOperation): return $"{{ let t_ = {E(from1)}; {string.Concat(to1.Elements.Select((x, n) => { if (x is IDiscardOperation) return ""; var p = P(x); return $"{{ {p.Pre} {p.Set($"t_.{n}.clone()")} }} "; }))}}}";
			case IFieldReferenceOperation { Field: { ContainingType.Name: "TextureAssets", Type: INamedTypeSymbol } sheet } when sheet.Name switch { "MagicPixel" => "MagicPixel", "ChatBack" => "Chat_Back", "InventoryBack" => "Inventory_Back", _ => null } is { } file9: return $"vanilla_pic(\"Images/{file9}\")"; case IInvocationOperation i: return ThingCall(i);
			case IPropertyReferenceOperation { Property: { IsIndexer: true, ContainingType.SpecialType: SpecialType.System_String }, Instance: { } word, Arguments: { Length: 1 } nth }: return $"({E(word)}).unit({E(nth[0].Value)})";
			case IPropertyReferenceOperation { Property: { Name: "Player", ContainingType.Name: "ModPlayer" }, Instance: { } whose9 } when Bare(whose9) is not IInstanceReferenceOperation: return E(whose9);
			case IIsTypeOperation { ValueOperand: IInvocationOperation { TargetMethod: { Name: "GetTile", ContainingType.Name: "TileLoader" } } got, TypeOperand: INamedTypeSymbol sort9 }: { var all9 = things.Where(t => Kind(t) == "ModTile" && Derives(t, sort9)).ToList(); return all9.Count == 0 ? "false" : $"{{ let k_ = {E(got.Arguments[0].Value)} as i32; [{string.Join(", ", all9.Select(t => Number("TILE", Key(t))))}].contains(&k_) }}"; }
			case IMemberReferenceOperation { Member: var m, Instance: var on }:
				if (AtTiles != null && m.IsStatic && Same1(m.ContainingType, AtTiles)) { if (m.Name == "ByID") return Standing(false); if (m.Name == "ByPosition") return Standing(true); }
				if (m.Name == "Type" && m.ContainingType.Name == "ModTileEntity") return Bare(on) is IInvocationOperation { TargetMethod: { Name: "GetInstance", TypeArguments: { Length: 1 } its } } && Meant(its[0]) is INamedTypeSymbol t9 ? $"{Number1(t9)}i32" : $"({(Bare(on) is IInstanceReferenceOperation ? "me" : E(on))}.class())";
				if (on?.Type?.Name == "MouseState") return m.Name switch { "LeftButton" => "(held_button(false) as i32)", "RightButton" => "(held_button(true) as i32)", "X" => "pointer().0", "Y" => "pointer().1", _ => null };
				if (m.Name == "IsVisible" && on is IMemberReferenceOperation { Member: { } ui } && Main1(ui, "InGameUI")) return "false"; if (m.Name == "CanTakeItemToPersonalInventory" && on != null && Bare(on) is IInvocationOperation { TargetMethod.Name: "ItemSpace" } space) return $"room_for({E(space.Instance)}, {E(space.Arguments[0].Value)})";
				if (OfSystem(m.ContainingType, "TimeSpan")) return m.Name switch { "Zero" => "Time(0)", "Days" => $"({E(on)}).parts().0", "Hours" => $"({E(on)}).parts().1", "Minutes" => $"({E(on)}).parts().2", "Seconds" => $"({E(on)}).parts().3", "Milliseconds" => $"({E(on)}).parts().4", "Ticks" => $"({E(on)}).0", "TotalSeconds" => $"({E(on)}).seconds()", "TotalMilliseconds" => $"(({E(on)}).seconds() * 1000.0)", "TotalMinutes" => $"(({E(on)}).seconds() / 60.0)", _ => throw new Unknown(o, "this of a time") }; if (OfSystem(m.ContainingType, "Stopwatch")) return m.Name switch { "Elapsed" => $"({E(on)}).elapsed()", "IsRunning" => $"({E(on)}).runs()", "ElapsedMilliseconds" => $"(({E(on)}).elapsed().seconds() * 1000.0) as i64", _ => throw new Unknown(o, "this of a clock") };
				if (m.Name == "Current" && m.ContainingType.Name == "Enumerator" && ThingType(m.ContainingType, o) != null) return $"{(Bare(on) is ILocalReferenceOperation l ? Id(l.Local.Name) : E(on))}.current()";
				if (m.ContainingType.Name == "MountData" && on is IMemberReferenceOperation { Member.Name: "_data" or "_data1", Instance: { } mount }) { int at = Array.IndexOf(OfMounts, m.Name); if (at < 0) throw new Unknown(o, "this of a mount"); string v = $"of_mount(({E(mount)}).whole(player::MOUNT), {at})"; return m.Name is "acceleration" or "runSpeed" or "dashSpeed" or "jumpSpeed" or "fallDamage" ? $"f32::from_bits({v} as u32)" : v; } break;
		}
		return null;
	}
	/// As the port's `facts("mount", kind)` gives them.
	static readonly string[] OfMounts = { "flightTimeMax", "fatigueMax", "heightBoost", "jumpHeight", "totalFrames", "buff", "acceleration", "runSpeed", "dashSpeed", "jumpSpeed", "fallDamage" };
	/// How wide and high the mod's furniture is.
	readonly Dictionary<INamedTypeSymbol, (int W, int H)> plans = new(SymbolEqualityComparer.Default);
	string Plans()
	{
		if (!statics.ContainsKey("PLANS")) statics["PLANS"] = $"thread_local! {{ static PLANS: std::rc::Rc<Vec<(i32, Plan)>> = std::rc::Rc::new(vec![{string.Join(", ", plans.Where(p => !Gone.Contains("tile:" + Names[p.Key])).Select(p => $"({Number("TILE", Key(p.Key))}, Plan({p.Value.W}, {p.Value.H}))"))}]); }}"; return "PLANS.with(|t_| t_.clone())";
	}
	/// What a mod says of its items besides their names, by their numbers.
	string OfItems()
	{
		if (statics.ContainsKey("OF_ITEMS")) return "OF_ITEMS.with(|t_| t_.clone())"; var all = things.Where(t => Kind(t) == "ModItem" && !Gone.Contains("item:" + Names[t])).SelectMany(t => { string of = TextsOf(t); return texts.Where(x => x.Key.StartsWith(of) && !x.Key[of.Length..].Contains('.') && x.Key[of.Length..] is not "Tooltip" && x.Value.Length < 4000).Select(x => $"({Number("ITEM", Key(t))}, {Table.Text(x.Key[of.Length..])}, {Table.Text(Media.Shown(x.Value))})"); }).ToList();
		statics["OF_ITEMS"] = $"thread_local! {{ static OF_ITEMS: std::rc::Rc<Vec<(i32, &'static str, &'static str)>> = std::rc::Rc::new(vec![{string.Join(", ", all)}]); }}"; return "OF_ITEMS.with(|t_| t_.clone())";
	}
	string OnBaseOf(IObjectCreationOperation n)
	{
		var c = n.Constructor.OriginalDefinition; var b = (INamedTypeSymbol)n.Type.BaseType; if (c.DeclaringSyntaxReferences.FirstOrDefault()?.GetSyntax() is not ConstructorDeclarationSyntax { Initializer: { } first } d || d.Body?.Statements.Count > 0 || Model(d.SyntaxTree).GetSymbolInfo(first).Symbol is not IMethodSymbol its) throw new Unknown(n, "how one is made of " + n.Type.Name);
		var given = n.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => a.Value).ToArray(); var args = first.ArgumentList.Arguments.Select(a => a.Expression is IdentifierNameSyntax x && c.Parameters.FirstOrDefault(p => p.Name == x.Identifier.ValueText) is { } p ? E(given[p.Ordinal]) : throw new Unknown(n, "how one is made of " + n.Type.Name)).ToArray(); return Family(b) != null ? Begun(its, args, n, b) : Own(its, null, args, n);
	}
	string ThingCall(IInvocationOperation i)
	{
		if (i.Instance != null && Slot(i.Instance) != null) return null; var m = i.TargetMethod.ReducedFrom ?? i.TargetMethod; var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToArray(); string A(int n) => E(a[n]); string On() => i.Instance == null || Bare(i.Instance) is IInstanceReferenceOperation ? "me.clone()" : E(i.Instance); string f = m.Name, c = m.ContainingType.Name; bool own = m.DeclaringSyntaxReferences.Length > 0; if (f == "SetShaderTexture" && Around(i)) return "()"; if (own) return null;
		if (c is "ModTileEntity" or "TileEntity") switch (f) { case "Place" when a.Length == 2: return $"{Placing(i)}({On()}.class(), {A(0)}, {A(1)})"; case "Kill" when a.Length == 2: return $"{Ending(i)}({On()}.class(), {A(0)}, {A(1)})"; default: throw new Unknown(i, c + "." + f + ", which is not known"); }
		if (f == "GetInstance" && c == "ModContent" && i.TargetMethod.TypeArguments.Length == 1 && AtTile(Meant(i.TargetMethod.TypeArguments[0]))) return $"{Type(AtTiles, i)}::made_as({Number1((INamedTypeSymbol)Meant(i.TargetMethod.TypeArguments[0]))})"; if (AtTile(inside?.ContainingType) && c == "NetMessage" && f == "SendData") return "()";
		if (c == "Enumerator" && m.ContainingType is { } turn && ThingType(turn, i) != null) return f switch { "MoveNext" => $"{(Bare(i.Instance) is ILocalReferenceOperation l ? Id(l.Local.Name) : E(i.Instance))}.move_next()", "Dispose" => "()", _ => null }; if (f == "GetEnumerator" && ThingType(m.ReturnType, i) != null) return $"Turn::of(({E(i.Instance)}).all())";
		if (c == "TagCompound") return f switch { "Add" or "Set" => $"{On()}.put({A(0)}.or_empty(), {E(Unboxed(a[1]))})", "ContainsKey" => $"{On()}.has({A(0)}.or_empty())", "Remove" => $"{On()}.remove({A(0)}.or_empty())", "Get" or "GetInt" or "GetBool" or "GetShort" or "GetLong" or "GetByte" or "GetFloat" or "GetDouble" or "GetString" or "GetCompound" or "GetAsInt" or "GetList" or "GetAsShort" or "GetAsLong" => $"{On()}.get::<{Type(m.ReturnType is INamedTypeSymbol r ? Meant(i.TargetMethod.ReturnType) : m.ReturnType, i)}>({A(0)}.or_empty())", _ => throw new Unknown(i, "this of what is written down") };
		if (OfSystem(m.ContainingType, "TimeSpan")) return f switch { "Add" or "op_Addition" => $"Time(({(i.Instance == null ? A(0) : On())}).0 + ({(i.Instance == null ? A(1) : A(0))}).0)", "Subtract" => $"Time(({On()}).0 - ({A(0)}).0)", "FromSeconds" => $"Time(({A(0)} as f64 * 1e7) as i64)", "FromMilliseconds" => $"Time(({A(0)} as f64 * 1e4) as i64)", "FromTicks" => $"Time({A(0)})", "ToString" when a.Length == 1 => $"({On()}).told(&{A(0)})", _ => throw new Unknown(i, "this of a time") };
		if (OfSystem(m.ContainingType, "Stopwatch")) return f switch { "Restart" or "Start" or "Stop" or "Reset" => $"({On()}).{Snake(f)}()", _ => throw new Unknown(i, "this of a clock") };
		switch (c + "." + f)
		{
			case "Utils.Swap" when Thing(a[0].Type) == "Item": return $"swap_items({A(0)}, {A(1)})"; case "Mouse.GetState": return "The"; case "Player.CountBuffs": return $"count_buffs({On()})"; case "Main.CloseNPCChatOrSign": return "close_talk()"; case "Main.CancelClothesWindow": return "()"; case "Recipe.FindRecipes": return "()"; case "Main.MouseTextHackZoom": return "()"; case "ModConfig.SaveChanges": return "save_settings()";
			case "Utils.WordwrapString" when a.Length == 5: { var p = P(a[4]); return $"{{ let (l_, n_) = wrapped({(Usual(a[1]) ? "Font(1, 1.0)" : E(a[1]))}, &{A(0)}, {A(2)} as f32, {A(3)}); {p.Pre} {p.Set("n_")} l_ }}"; } case "Array.Resize": { var p = P(a[0]); return $"{{ {p.Pre} let l_ = ({p.Get}).resized({A(1)}); {p.Set("l_")} }}"; } case "Utils.Width" when Type(a[0].Type, i) == "Pic": return $"({A(0)}).1"; case "Utils.Height" when Type(a[0].Type, i) == "Pic": return $"({A(0)}).2";
			case "Item.SetDefaults" when a.Length >= 1 && a.Skip(1).All(x => x.ConstantValue.HasValue || Bare(x) is IDefaultValueOperation || Bare(x).ConstantValue.HasValue): return $"becomes({On()}, {A(0)})"; case "Player.QuickSpawnItem" when a.Length == 3 && Thing(a[1].Type) == "Item": return $"{{ let (p_, i_) = ({On()}, {A(1)}); drop(p_.centre(), i_.kind(), {A(2)}); }}"; case "ILocalizedModTypeExtensions.GetLocalization" when Bare(a[0]) is IInvocationOperation { TargetMethod: { Name: "GetItem", ContainingType.Name: "ItemLoader" } } ask: return $"item_text({OfItems()}, {E(ask.Arguments[0].Value)}, &{A(1)})"; case "TileObjectData.GetTileInfo": return "()"; case "TileObjectData.GetTileData" when a.Length >= 2 && a[0].Type.SpecialType is SpecialType.System_Int32 or SpecialType.System_UInt16: return $"plan({Plans()}, {A(0)} as i32)"; case "TileObjectData.GetTileData" when a.Length == 1: return $"plan({Plans()}, ({A(0)}).whole(tile::KIND))"; case "Encoding.GetBytes" when a.Length == 1 && a[0].Type.SpecialType == SpecialType.System_String: return $"({A(0)}).bytes()"; case "ItemIO.Load" when a.Length == 1: return $"item_told({A(0)})"; case "ItemIO.Save": return $"item_said({A(0)})"; case "Item.TurnToAir": return $"becomes({On()}, 0)"; case "Item.Clone": return $"like_item({On()})";
		}
		return null;
	}
	/// An item made for now that is kept after all.
	static string Stays(string v, ITypeSymbol t) => Thing(t) == "Item" && v != "loose_item()" ? $"kept_item({v})" : v;
	static int PartOf(IFieldSymbol f) => f.ContainingType.TupleElements.IndexOf(f.ContainingType.TupleElements.First(x => x.Name == f.Name || x.CorrespondingTupleField?.Name == (f.CorrespondingTupleField ?? f).Name));
	Place ThingPlace(IOperation o)
	{
		if (o is IArrayElementReferenceOperation { Indices.Length: 1, ArrayReference: IFieldReferenceOperation { Field: { Name: "inventory" or "armor", ContainingType.Name: "Player" } } } slot) { string at1 = MoreValue(o); return new($"let e_ = {at1};", "e_", v => $"lay_item(e_, {v});"); }
		if (o is not IMemberReferenceOperation { Member: var m } r) return null;
		// A part of a tuple: the whole of it is put back.
		if (o is IFieldReferenceOperation { Field: { ContainingType.IsTupleType: true } part5, Instance: { } whole5 }) { var p5 = P(whole5); int n5 = PartOf(part5); return new(p5.Pre, $"({p5.Get}).{n5}.clone()", v => $"{{ let part_ = {v}; let mut whole_ = {p5.Get}; whole_.{n5} = part_; {p5.Set("whole_")} }}"); }
		if (settings.TryGetValue(m, out string set) && Regex.Match(set, "set_to\\((\".*?\")\\)") is { Success: true } named && TypeOf(m).SpecialType is SpecialType.System_Boolean or SpecialType.System_Single or SpecialType.System_Double or SpecialType.System_Int32) return new("", set, v => $"change_setting({named.Groups[1].Value}, ({v}) as {(TypeOf(m).SpecialType == SpecialType.System_Boolean ? "i32 as " : "")}f32);");
		if (r.Instance?.Type?.Name == "TagCompound" && r is IPropertyReferenceOperation { Property.IsIndexer: true, Arguments: { Length: 1 } k0, Parent: ISimpleAssignmentOperation { Target: { } into9 } } && into9 == r) return new($"let e_ = ({E(r.Instance)}).clone();", "()", v => $"e_.put({E(k0[0].Value)}.or_empty(), {v});"); if (r.Instance?.Type?.Name == "TagCompound" && r is IPropertyReferenceOperation { Property.IsIndexer: true, Arguments: { Length: 1 } k }) return new("", $"{E(r.Instance)}.get::<Str>({E(k[0].Value)}.or_empty())", v => throw new Unknown(o, "this in what is written down"));
		if (m.Name == "ScissorTestEnable") return new("", "false", v => $"let _ = {v};"); if (m.Name == "ScissorRectangle") return new("", "Rect(0, 0, screen().0, screen().1)", v => $"scissor({v});"); if (Main1(m, "mouseItem")) return new("", "pointer_item()", v => $"lay_item(pointer_item(), {v});");
		if (Main1(m, "hoverItemName")) return new("", "Str::of(\"\")", v => $"hint(({v}).or_empty());"); if (Main1(m, "HoverItem")) return new("", "passing_item()", v => $"hover_item({v});");
		// What a window has taken nobody behind it may have.
		if (m.Name is "mouseLeft" or "mouseRight" or "mouseLeftRelease" or "mouseRightRelease" && Main1(m, m.Name)) { string right = m.Name.StartsWith("mouseRight") ? "true" : "false"; return new("", m.Name.EndsWith("Release") ? $"fresh_button({right})" : $"held_button({right})", v => $"take_button({right}, {v});"); } if (m.Name is "recBigList" or "editSign" or "editChest" && Main1(m, m.Name)) return new("", "false", v => $"let _ = {v};");
		if (m.Name == "ID" && AtTile(m.ContainingType) && r.Instance is { } on) return new($"let e_ = {(Bare(on) is IInstanceReferenceOperation ? "me.clone()" : E(on))};", "e_.f_ID()", v => $"e_.put_f_ID({v});"); if (m.Name is "Position" or "type" && AtTile(m.ContainingType) && r.Instance is { } on2) return new($"let e_ = {(Bare(on2) is IInstanceReferenceOperation ? "me.clone()" : E(on2))};", $"e_.f_{m.Name}()", v => $"e_.put_f_{m.Name}({v});");
		return null;
	}
	/// Statements that are nothing here: a name for a method that is only asked by its name, and a value nobody looks at.
	bool Hollow(IOperation o)
	{
		if (o is IVariableDeclarationGroupOperation g && g.Declarations.SelectMany(d => d.Declarators).ToList() is { Count: 1 } one) { var v = one[0].Symbol; if (OfSystem(v.Type, "MethodInfo")) return true; if (v.Type.SpecialType == SpecialType.System_Object) { IOperation top = o; while (top.Parent != null) top = top.Parent; return !top.Descendants().Any(x => x is ILocalReferenceOperation l && Same1(l.Local, v)); } } return false;
	}
	/// A method that gives back an `object` that is always a text.
	string Back(IMethodSymbol m, IOperation body) => m.ReturnType.SpecialType == SpecialType.System_Object && body.Descendants().OfType<IReturnOperation>().Where(r => r.ReturnedValue != null).ToList() is { Count: > 0 } all && all.All(r => Unboxed(r.ReturnedValue).Type?.SpecialType == SpecialType.System_String) ? "Str" : Type(m.ReturnType, body);
}
