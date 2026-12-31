// What a mod's classes say about its things: SetDefaults, SetStaticDefaults, AddRecipes and ModifyNPCLoot become the .toml files of the port. Only what is written
// there as a fixed value is taken; everything else is in the report.
using System; using System.Collections.Generic; using System.Globalization; using System.IO; using System.Linq; using System.Text; using System.Text.RegularExpressions;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

/// A thing of a mod by its name (`ember_test:blade`), where C# has its number.
record Named(string Key);
/// Text that goes into a .toml file as it is.
record Plain(string Text);

class Report
{
	public readonly List<(string Where, string What)> Lost = new(), Notes = new(); public readonly SortedDictionary<string, int> Done = new();
	/// What stands elsewhere already: the kinds of rules that became changes in the lists.
	public readonly HashSet<string> Quiet = new();
	public void Miss(string where, string what) { if (Quiet.Any(q => what.Contains(q)) || what.Contains("SpawnModBiomes") || what.Contains("NPCBestiaryDraw")) return; if (!Lost.Contains((where, what))) Lost.Add((where, what)); }
	public void Note(string where, string what) { if (!Notes.Contains((where, what))) Notes.Add((where, what)); }
	public void Did(string what) => Done[what] = Done.GetValueOrDefault(what) + 1;
}

class Table
{
	readonly List<(string, object)> all = new();
	public object this[string k] { get => all.LastOrDefault(a => a.Item1 == k).Item2; set { all.RemoveAll(a => a.Item1 == k); all.Add((k, value)); } }
	public void Remove(string k) => all.RemoveAll(a => a.Item1 == k);
	public bool Has(string k) => all.Any(a => a.Item1 == k);
	public void Default(string k, object v) { if (!Has(k)) this[k] = v; }
	public static string Text(object v) => v switch
	{
		string s => "\"" + string.Concat(s.Select(c => c switch { '"' => "\\\"", '\\' => "\\\\", '\n' => "\\n", '\t' => "\\t", < ' ' => "", _ => c.ToString() })) + "\"",
		bool b => b ? "true" : "false", Plain p => p.Text, Named n => Text(n.Key),
		float or double => Convert.ToDouble(v).ToString("0.0######", CultureInfo.InvariantCulture), _ => Convert.ToString(v, CultureInfo.InvariantCulture),
	};
	public string Write(string head) => "[[" + head + "]]\n" + string.Concat(all.Select(a => a.Item1 + " = " + Text(a.Item2) + "\n"));
}

partial class Translation
{
	public readonly TmodFile Mod; public readonly Compilation C; public readonly Report Report = new(); public readonly string Name; readonly string to;
	readonly Dictionary<string, string> texts; readonly Dictionary<string, Dictionary<long, string>> ids = new();
	public readonly Dictionary<INamedTypeSymbol, string> Names = new(SymbolEqualityComparer.Default); readonly List<INamedTypeSymbol> things;
	readonly Dictionary<string, StringBuilder> files = new(); readonly bool multiplied;

	/// One for each file: a new one each time costs minutes with a big mod.
	readonly Dictionary<SyntaxTree, SemanticModel> models = new();
	SemanticModel Model(SyntaxTree t) => models.TryGetValue(t, out var m) ? m : models[t] = C.GetSemanticModel(t);

	public static string Snake(string s)
	{
		s = Regex.Replace(Regex.Replace(s, "([a-z0-9])([A-Z])", "$1_$2"), "([A-Z]+)([A-Z][a-z])", "$1_$2").ToLowerInvariant();
		s = Regex.Replace(s, "[^a-z0-9_]", "_"); return char.IsLetter(s[0]) ? s : "m" + s;
	}
	static readonly string[] Kinds = { "ModItem", "ModProjectile", "ModNPC", "ModBuff", "ModPlayer", "ModTile" };
	public static string Kind(ITypeSymbol t)
	{
		if (t is ITypeParameterSymbol && meant.TryGetValue(t, out var real)) t = real; if (AtTile(t) || Several(t)) return null; for (; t != null; t = t.BaseType) if (t.ContainingNamespace?.ToDisplayString() is "Terraria.ModLoader" || t.Name == "ModConfig" && t.ContainingNamespace?.ToDisplayString() == "Terraria.ModLoader.Config") return t is INamedTypeSymbol { TypeKind: TypeKind.Class } ? t.Name : null; return null;
	}

	public Translation(TmodFile mod, Compilation c, string idFile, string folder, List<Needed> needs = null)
	{
		foreach (var n in needs ?? new()) Others[n.Name] = n;
		Mod = mod; C = c; to = folder; Name = Snake(mod.Name); texts = Media.Texts(mod); multiplied = Media.Multiplied(mod.Files.Keys.Where(k => k.EndsWith(".rawimg")).Select(k => mod.Files[k]));
		foreach (string[] l in File.ReadLines(idFile).Select(l => l.Split('\t')).Where(l => l.Length == 4 && l[2] is "Int16" or "Int32" && l[1] != "Count"))
		{
			if (!ids.TryGetValue(l[0], out var d)) d = ids[l[0]] = new();
			if (long.TryParse(l[3], out long n)) d.TryAdd(n, l[1]);
		}
		FindSeveral(); things = c.SyntaxTrees.SelectMany(t => t.GetRoot().DescendantNodes().OfType<TypeDeclarationSyntax>().Select(d => Model(t).GetDeclaredSymbol(d))).OfType<INamedTypeSymbol>()
			.Distinct<INamedTypeSymbol>(SymbolEqualityComparer.Default).Where(t => !t.IsAbstract && !t.IsGenericType && Kind(t) != null && !OnForeign(t)).OrderBy(t => t.ToDisplayString(), StringComparer.Ordinal).ToList();
		Call(things, Names);
	}

	string Vanilla(string of, object number) => number is Named n ? n.Key : number != null && number is not string && ids[of].TryGetValue(Convert.ToInt64(number), out string s) ? s : null;
	public static string Where(ISymbol s) => s.ContainingType == null || s is INamedTypeSymbol ? s.Name : s.ContainingType.Name + "." + s.Name;
	static string Short(SyntaxNode n) { string t = Regex.Replace(n.ToString(), @"\s+", " "); return "`" + (t.Length > 100 ? t[..100] + "..." : t) + "`"; }

	IOperation Body(IMethodSymbol m)
	{
		var d = m?.DeclaringSyntaxReferences.FirstOrDefault()?.GetSyntax(); if (d == null) return null;
		var model = Model(d.SyntaxTree); if (d is ArrowExpressionClauseSyntax) return model.GetOperation(d) as IBlockOperation; if (d is LocalFunctionStatementSyntax && m.IsStatic) return (model.GetOperation(d) as ILocalFunctionOperation)?.Body; return (model.GetOperation(d) as IMethodBodyBaseOperation) is { } b ? b.BlockBody ?? b.ExpressionBody : null;
	}
	/// The method of a class or of the mod's own classes it comes from.
	static readonly System.Text.RegularExpressions.Regex ByColumn = new(@"\.Frame\(([2-9]), Main\.npcFrameCount\[[\w.]+\], NPC\.frame\.Y / Main\.npcFrameCount\[[\w.]+\], NPC\.frame\.Y % Main\.npcFrameCount\[[\w.]+\]");
	readonly Dictionary<INamedTypeSymbol, (int wide, int high)> columned = new(SymbolEqualityComparer.Default);
	static IMethodSymbol Own(INamedTypeSymbol t, string name, Func<IMethodSymbol, bool> which = null)
	{
		for (; t != null && t.DeclaringSyntaxReferences.Length > 0; t = t.BaseType) if (t.GetMembers(name).OfType<IMethodSymbol>().FirstOrDefault(m => which?.Invoke(m) ?? true) is { } m) return m; return null;
	}
	/// What `new T?(x)` holds.
	static IOperation Maybe(IOperation o) => Bare(o) is IObjectCreationOperation { Type: INamedTypeSymbol { OriginalDefinition.SpecialType: SpecialType.System_Nullable_T }, Arguments: { Length: 1 } a } ? a[0].Value : null;
	static IEnumerable<IOperation> Statements(IOperation b) => b is IBlockOperation k ? k.Operations.SelectMany(Statements) : new[] { b };
	static IOperation Bare(IOperation o) { while (o is IConversionOperation or IParenthesizedOperation) o = o is IConversionOperation c ? c.Operand : ((IParenthesizedOperation)o).Operand; return o; }

	static readonly Dictionary<string, int> Ammo = new() { ["None"] = 0, ["Gel"] = 23, ["Arrow"] = 40, ["Coin"] = 71, ["FallenStar"] = 75, ["Bullet"] = 97, ["Sand"] = 169, ["Dart"] = 283, ["Rocket"] = 771, ["Solution"] = 780, ["Flare"] = 931, ["Snowball"] = 949, ["StyngerBolt"] = 1261, ["CandyCorn"] = 1783, ["JackOLantern"] = 1785, ["Stake"] = 1836, ["NailFriendly"] = 3108 };
	/// A thing by the name of its class.
	Named ByClass(string kind, string named) => Names.FirstOrDefault(n => n.Key.Name == named.Split('/').Last() && Kind(n.Key) == kind).Value is { } found ? new(Name + ":" + found) : null;
	/// A fixed value: a number, a text, true or false, a thing of the mod.
	object Value(IOperation o)
	{
		if (Maybe(o) is { } inner) return Value(inner);
		if (o.ConstantValue.HasValue) return o.ConstantValue.Value;
		if (o is IConversionOperation { Type.SpecialType: SpecialType.System_Int32 } cut && Value(cut.Operand) is { } uncut) return uncut is float or double ? (long)Math.Truncate(Convert.ToDouble(uncut)) : uncut;
		o = Bare(o);
		if (o.ConstantValue.HasValue) return o.ConstantValue.Value;
		if (bound.Count > 0) { if (o is ILocalReferenceOperation or IParameterReferenceOperation && bound.TryGetValue(o is ILocalReferenceOperation bl ? bl.Local : ((IParameterReferenceOperation)o).Parameter, out object now)) return now is List<object> ? null : now; if (o is IArrayElementReferenceOperation { Indices: { Length: 1 } at0 } cell && ValuesOf(cell.ArrayReference) is { } row && Value(at0[0]) is { } place && Convert.ToInt32(place) is var p0 && p0 >= 0 && p0 < row.Count) return row[p0]; }
		switch (o)
		{
			case IInvocationOperation i when i.TargetMethod.ContainingType.Name == "ModContent" && i.TargetMethod.TypeArguments.Length == 1 && Key(i.TargetMethod.TypeArguments[0]) is { } n: return new Named(n);
			case IInvocationOperation i when i.TargetMethod.Name is "buyPrice" or "sellPrice":
				var p = i.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => Value(a.Value)).ToList(); if (p.Contains(null)) return null;
				return p.Aggregate(0L, (a, b) => a * 100 + Convert.ToInt64(b)) * (i.TargetMethod.Name == "sellPrice" ? 5 : 1);
			case IBinaryOperation b when Value(b.LeftOperand) is { } l and not (string or bool or Named) && Value(b.RightOperand) is { } r and not (string or bool or Named):
				double x = Convert.ToDouble(l), y = Convert.ToDouble(r); double? v = b.OperatorKind switch { BinaryOperatorKind.Add => x + y, BinaryOperatorKind.Subtract => x - y, BinaryOperatorKind.Multiply => x * y, _ => null };
				return v == null ? null : l is float or double || r is float or double ? v : (object)(long)v;
			case IFieldReferenceOperation f when f.Field.ContainingType.Name == "AmmoID" && Ammo.TryGetValue(f.Field.Name, out int ammo): return ammo;
			case IMemberReferenceOperation { Member: { IsStatic: true, DeclaringSyntaxReferences.Length: 1 } sm } when deep < 8 && Fixed(sm) is { } behind: return behind;
			case IFieldReferenceOperation { Field: { IsStatic: true, IsReadOnly: true, DeclaringSyntaxReferences: { Length: 1 } d } } f when d[0].GetSyntax() is VariableDeclaratorSyntax { Initializer.Value: { } first } && Model(first.SyntaxTree).GetConstantValue(first) is { HasValue: true, Value: { } fixedValue }: return fixedValue;
			// Mod.Find<ModProjectile>("Bolt").Type
			case IPropertyReferenceOperation { Property.Name: "Type" } t when Bare(t.Instance ?? t) is IInvocationOperation { TargetMethod: { Name: "Find", TypeArguments: { Length: 1 } of } } find && find.Arguments[0].Value.ConstantValue is { HasValue: true, Value: string named } && ByClass(of[0].Name, named) is { } thing: return thing;
			case IMemberReferenceOperation { Member: { IsStatic: true, Name: "Instance" } } dc when Kind(dc.Type) == "DamageClass" && Key(dc.Type) is { } kind: return new Named(kind); case IFieldReferenceOperation { Field: { Name: "CommonMaxStack" } }: return 9999;
			case IMemberReferenceOperation { Instance: IPropertyReferenceOperation { Property.Name: "Projectile" or "NPC" or "Item" } } mine when saying != null && (mine.Member.Name == "MaxUpdates" ? saying.TryGetValue("extraUpdates", out object eu) ? Convert.ToInt64(eu) + 1 : saying.GetValueOrDefault("MaxUpdates") ?? 1L : saying.GetValueOrDefault(mine.Member.Name)) is { } earlier: return earlier;
			case IInvocationOperation { TargetMethod: { Name: "SecondsToFrames" or "MinutesToFrames", DeclaringSyntaxReferences.Length: 1 } } frames when Value(frames.Arguments[0].Value) is { } time and not (string or bool or Named): return (long)(Convert.ToDouble(time) * (frames.TargetMethod.Name[0] == 'S' ? 60 : 3600));
			// `Tier.StorageUnitTileType`, where the class says which of the mod's fixed things its `Tier` is.
			case IPropertyReferenceOperation { Property: { IsStatic: false, IsIndexer: false, ContainingType.DeclaringSyntaxReferences.Length: > 0 } of1, Instance: { } holder } when deep < 8 && Bare(holder) is IPropertyReferenceOperation && ClassOf(holder) is { } its:
				{ var was = concrete; concrete = its; deep++; try { for (var c3 = its; c3 != null; c3 = c3.BaseType) if (c3.GetMembers(of1.Name).OfType<IPropertySymbol>().FirstOrDefault() is { DeclaringSyntaxReferences.Length: 1 } its1) return its1.SetMethod == null ? Fixed(its1) : null; return null; } finally { concrete = was; deep--; } }
			case IPropertyReferenceOperation { Property: { IsStatic: false, IsIndexer: false } vp } own when deep < 8 && concrete != null && Bare(own.Instance ?? own) is IInstanceReferenceOperation && vp.DeclaringSyntaxReferences.Length == 1:
				for (var c2 = concrete; c2 != null; c2 = c2.BaseType) if (c2.GetMembers(vp.Name).OfType<IPropertySymbol>().FirstOrDefault() is { DeclaringSyntaxReferences.Length: 1 } said) return said.SetMethod == null ? Fixed(said) : null; return null;
			case IPropertyReferenceOperation { Property: { IsStatic: true, ContainingType.Name: "SoundID" } } heard: return new Named(heard.Property.Name);
			case IFieldReferenceOperation f when f.Field.ContainingType.Name is "SoundID" or "DamageClass" or "RecipeGroupID": return new Named(f.Field.Name);
			case IPropertyReferenceOperation q when q.Property.ContainingType.Name == "DamageClass": return new Named(q.Property.Name);
			case IObjectCreationOperation c when c.Type.Name == "SoundStyle" && c.Arguments.Length > 0 && Value(c.Arguments[0].Value) is string s && s.StartsWith(Mod.Name + "/"): return Sound(s[(Mod.Name.Length + 1)..]);
		}
		return null;
	}

	/// What the variables of a method that is gone through step by step are now: one value, or a list.
	readonly Dictionary<ISymbol, object> bound = new(SymbolEqualityComparer.Default);
	List<object> ValuesOf(IOperation o)
	{
		o = Bare(o); if (o is ILocalReferenceOperation l) return bound.GetValueOrDefault(l.Local) as List<object>; if (o is IParameterReferenceOperation p) return bound.GetValueOrDefault(p.Parameter) as List<object>;
		return o is IArrayCreationOperation { Initializer: { } z } ? z.ElementValues.Select(Value).ToList() is var all && !all.Contains(null) ? all : null : null;
	}
	int deep; Dictionary<string, object> saying;
	/// The class whose values are read: what it says itself counts, not what the class says it is built on.
	INamedTypeSymbol concrete; List<IOperation> leaving;
	/// What a static variable of the mod begins with, or a static property answers: a price by a name.
	/// Which class a fixed thing of the mod is of: `Tier => StorageUnitTier.Basic;`, and somewhere `StorageUnitTier.Basic = new TierBasic()`, once.
	INamedTypeSymbol ClassOf(IOperation o)
	{
		o = Bare(o); if (o is IObjectCreationOperation made0) return made0.Type as INamedTypeSymbol; if (o is not IPropertyReferenceOperation { Property: { IsIndexer: false } p } r || deep > 8) return null;
		if (p.IsStatic) { if (once == null) { once = new(SymbolEqualityComparer.Default); foreach (var tree in C.SyntaxTrees) foreach (var a in tree.GetRoot().DescendantNodes().OfType<AssignmentExpressionSyntax>().Where(a => a.Right is ObjectCreationExpressionSyntax)) if (Model(tree).GetSymbolInfo(a.Left).Symbol is IPropertySymbol { IsStatic: true } to1 && Model(tree).GetTypeInfo(a.Right).Type is INamedTypeSymbol of) once[to1] = once.ContainsKey(to1) ? null : of; } return once.GetValueOrDefault(p); }
		if (concrete == null || Bare(r.Instance ?? r) is not IInstanceReferenceOperation) return null; deep++;
		try { for (var c = concrete; c != null; c = c.BaseType) if (c.GetMembers(p.Name).OfType<IPropertySymbol>().FirstOrDefault() is { SetMethod: null, DeclaringSyntaxReferences: { Length: 1 } d }) return d[0].GetSyntax() is PropertyDeclarationSyntax { ExpressionBody: { } x } && Model(x.SyntaxTree).GetOperation(x.Expression) is { } v ? ClassOf(v) : null; return null; } finally { deep--; }
	}
	Dictionary<ISymbol, INamedTypeSymbol> once;
	object Fixed(ISymbol m)
	{
		var d = m.DeclaringSyntaxReferences[0].GetSyntax(); var e = d switch { VariableDeclaratorSyntax v => v.Initializer?.Value, PropertyDeclarationSyntax { ExpressionBody: { } x } => x.Expression, PropertyDeclarationSyntax { Initializer: { } i } => i.Value, PropertyDeclarationSyntax { AccessorList.Accessors: { Count: 1 } a } when a[0].Body?.Statements is { Count: 1 } b && b[0] is ReturnStatementSyntax r => r.Expression, _ => null };
		if (e == null) return null; deep++; try { return Model(e.SyntaxTree).GetOperation(e) is { } o ? Value(o) : null; } finally { deep--; }
	}

	/// The assignments of a method to its thing (`Item.damage = 5`), and the thing it is a copy of.
	Dictionary<string, object> Values(IMethodSymbol m, string thing, out object copied)
	{
		var all = new Dictionary<string, object>(); copied = null; if (m == null) return all; saying = all; bool top = leaving == null; if (top && m.Name == "SetDefaults" && Kind(m.ContainingType) is "ModNPC" or "ModProjectile") leaving = rest[concrete] = new(); var left = leaving;
		foreach (var s in Statements(Body(m)))
		{
			if (s is IReturnOperation { ReturnedValue: null } or IEmptyOperation) continue;
			var e = s is IExpressionStatementOperation x ? Bare(x.Operation) : null;
			if (e is IInvocationOperation c && c.TargetMethod.Name == "CloneDefaults") { copied = Value(c.Arguments[0].Value); continue; }
			if (e is IInvocationOperation { TargetMethod.Name: "RegisterItemAnimation" } moving && moving.Arguments.Length == 2 && Bare(moving.Arguments[1].Value) is IObjectCreationOperation { Type.Name: "DrawAnimationVertical", Arguments: var how } still && how.Length >= 2)
			{
				var parts = how.OrderBy(x => x.Parameter.Ordinal).Select(x => Value(x.Value)).ToList();
				if (parts[0] is int or long && parts[1] is int or long) { long ticks = Convert.ToInt64(parts[0]); all["frames"] = parts[1]; all["frame_time"] = ticks > 1000 || still.Initializer?.Syntax.ToString().Contains("NotActuallyAnimating = true") == true ? 0L : ticks; if (parts.Count > 2 && parts[2] is true) all["frames_back"] = true; continue; }
			}
			if (e is IInvocationOperation named && thing == "Item" && Defaults(named, all)) continue;
			// A method of its own without arguments, perhaps one that each class of its kind has: what it says counts here.
			if (e is IInvocationOperation { Arguments.Length: 0, TargetMethod: { IsStatic: false, ReturnsVoid: true } } part && thing != "" && OnThis(part.Instance) && Bare(part.Instance).Syntax is not BaseExpressionSyntax && deep < 6 && Own(concrete, part.TargetMethod.Name, q => q.Parameters.Length == 0) is { } its && Body(its) is { } inner && !inner.DescendantsAndSelf().Any(q => q is IVariableDeclarationOperation or IReturnOperation { ReturnedValue: not null } or IReturnOperation { IsImplicit: false }))
			{ deep++; var more = Values(its, thing, out object of); deep--; foreach (var v in more) all[v.Key] = v.Value; copied ??= of; saying = all; continue; }
			if (e is IInvocationOperation u && u.Instance?.Syntax is BaseExpressionSyntax) { var below = Values(Own(m.ContainingType.BaseType, m.Name), thing, out object from); foreach (var v in below) all[v.Key] = v.Value; copied ??= from; saying = all; continue; }
			if (e is IInvocationOperation { TargetMethod.Name: "LifeMaxNERB" } nerb && nerb.Arguments.FirstOrDefault(x => x.Parameter.Name == "normal") is { } usual && Value(usual.Value) is { } much) { all["lifeMax"] = much; continue; }
			if (e is ICompoundAssignmentOperation { Target: IMemberReferenceOperation { Instance: IPropertyReferenceOperation { Property.Name: var pn }, Member.Name: var mn } } times && pn == thing && all.TryGetValue(mn, out object sofar) && sofar is not (string or bool or Named) && Value(times.Value) is { } by and not (string or bool or Named)) { double p1 = Convert.ToDouble(sofar), p2 = Convert.ToDouble(by); double? res = times.OperatorKind switch { BinaryOperatorKind.Multiply => p1 * p2, BinaryOperatorKind.Add => p1 + p2, BinaryOperatorKind.Subtract => p1 - p2, BinaryOperatorKind.Divide when p2 != 0 => p1 / p2, _ => null }; if (res is { } got) { all[mn] = sofar is float or double ? got : (object)(long)got; continue; } }
			if (e is ISimpleAssignmentOperation { Target: IMemberReferenceOperation { Member.Name: "UseSound" or "HitSound" or "DeathSound" or "BossBar" }, Value: var none0 } && none0.DescendantsAndSelf().Any(x => x.ConstantValue is { HasValue: true, Value: null })) continue;
			bool ok = false;
			for (var a = e as ISimpleAssignmentOperation; a != null; a = Bare(a.Value) as ISimpleAssignmentOperation)
			{
				var from = a.Value; while (Bare(from) is ISimpleAssignmentOperation next) from = next.Value;
				object v = Value(from); ok = v != null; if (!ok) break;
				string into = a.Target switch
				{
					IMemberReferenceOperation r when Bare(r.Instance ?? r) is IPropertyReferenceOperation { Property.Name: var n } && n == thing => r.Member.Name,
					IPropertyReferenceOperation { Property.Name: "AIType" or "AnimationType" or "BannerItem" } r => r.Property.Name,
					// Main.projFrames[Type] = 4
					IArrayElementReferenceOperation r when r.ArrayReference is IFieldReferenceOperation f => "[" + f.Field.Name + "]", _ => null,
				};
				ok = into != null; if (ok) all[into] = v;
			}
			if (!ok && left != null) left.Add(s); else if (!ok) Report.Miss(Where(m), "not a fixed value: " + Short(s.Syntax));
		}
		if (top) leaving = null; return all;
	}

	string Text(INamedTypeSymbol t, string group, string end)
	{
		if (!texts.TryGetValue($"Mods.{Mod.Name}.{group}.{t.Name}.{end}", out string s)) return null;
		for (int i = 0; i < 8 && Regex.Match(s, @"\{\$([\w.]+)[^}]*\}") is { Success: true } m; i++)
			if (texts.TryGetValue(m.Groups[1].Value, out string v)) s = s.Replace(m.Value, v); else { Report.Note(Where(t), "its text uses " + m.Value + ", which is not in the mod"); break; }
		return s;
	}
	void Titles(Table t, INamedTypeSymbol c, string group)
	{
		t["title"] = Text(c, group, "DisplayName") ?? Regex.Replace(c.Name, "([a-z0-9])([A-Z])", "$1 $2");
		if ((Text(c, group, "Tooltip") ?? Text(c, group, "Description")) is { Length: > 0 } s) t["tooltip"] = s;
	}
	StringBuilder To(string file) => files.TryGetValue(file, out var b) ? b : files[file] = new();
	/// What the game's loader did not take last time: a part of a file, the value in it (or none: all of it), and why.
	public readonly Dictionary<string, (string Field, string Why)> Unwanted = new();
	/// What is not in the files for that, as `npc:NAME`.
	readonly HashSet<string> Gone = new();
	void Add(string file, string head, Table t)
	{
		string text = t.Write(head), name = head + " " + (t["name"] ?? t["result"] ?? t["npc"] ?? "");
		// `Untimed` takes that line out of the finished file, so what the game refused is written down without it.
		while (Unwanted.TryGetValue(text, out var r) || file == "npcs.toml" && Unwanted.TryGetValue(text.Replace("\nframe_time = 8\n", "\n"), out r))
		{
			if (r.Field == "" || !t.Has(r.Field)) { Report.Miss(name, "all of it is left out, the game does not take it: " + r.Why); Gone.Add(head + ":" + t["name"]); return; }
			Report.Miss(name, r.Field + " = " + Table.Text(t[r.Field]) + ": the game does not take it: " + r.Why); t.Remove(r.Field); text = t.Write(head);
		}
		To(file).Append(text).Append('\n');
	}

	/// Its picture as Images/NAME.png; the size, if it has one of its own.
	/// The code of an NPC says which of its pictures shows, so they do not follow each other by themselves.
	void Untimed(string name) { if (files.TryGetValue("npcs.toml", out var all)) files["npcs.toml"] = new StringBuilder(Regex.Replace(all.ToString(), "(\\[\\[npc\\]\\]\\nname = \"" + Regex.Escape(name) + "\"\\n(?:(?!\\[\\[).*\\n)*?)frame_time = 8\\n", "$1")); }
	(int W, int H)? Picture(INamedTypeSymbol t, string name, string more = "", string path = null)
	{
		IMethodSymbol p = null; for (var at = t; p == null && at is { DeclaringSyntaxReferences.Length: > 0 }; at = at.BaseType) p = at.GetMembers("Texture").OfType<IPropertySymbol>().FirstOrDefault()?.GetMethod;
		if (path == null && p?.DeclaringSyntaxReferences.FirstOrDefault()?.GetSyntax() is { } d) path = Model(d.SyntaxTree) is var model && d.DescendantNodesAndSelf().OfType<ExpressionSyntax>().Select(e => model.GetConstantValue(e)).FirstOrDefault(v => v.HasValue && v.Value is string).Value is string s ? s : null;
		path ??= t.ToDisplayString().Replace('.', '/');
		if (path.StartsWith("Terraria/")) { Report.Note(Where(t), "it has the picture of vanilla's " + path[(path.LastIndexOf('/') + 1)..] + "; here that of what it is `like`"); return null; }
		string own = path[(path.IndexOf('/') + 1)..] + more; int w, h; byte[] png; string made = Path.Combine(to, "Images", name + ".png");
		// From an earlier try.
		if (File.Exists(made)) { Report.Did("pictures"); var head = new byte[32]; using var f = File.OpenRead(made); f.ReadExactly(head); return Media.Size(head); }
		if (Mod.Files.TryGetValue(own + ".rawimg", out byte[] b)) { (w, h, b) = Media.Raw(b, multiplied); Directory.CreateDirectory(Path.Combine(to, "Images")); Press(made, w, h, b); Report.Did("pictures"); return (w, h); }
		else if (Mod.Files.TryGetValue(own + ".png", out png)) (w, h) = Media.Size(png);
		else { if (more == "") Report.Miss(Where(t), "its picture " + own + " is not in the mod"); return null; }
		Directory.CreateDirectory(Path.Combine(to, "Images")); File.WriteAllBytes(Path.Combine(to, "Images", name + ".png"), png); Report.Did("pictures"); return (w, h);
	}
	/// Pictures are pressed beside the reading, on all cores; no more of them wait than there is memory for.
	readonly List<System.Threading.Tasks.Task> pressing = new(); readonly HashSet<string> pressed = new();
	void Press(string made, int w, int h, byte[] rgba)
	{
		if (!pressed.Add(made)) return;
		pressing.RemoveAll(p => p.IsCompletedSuccessfully); if (pressing.Count >= 2 * Environment.ProcessorCount) System.Threading.Tasks.Task.WaitAny(pressing.ToArray());
		// Whole or not at all: a file that is there counts as made.
		pressing.Add(System.Threading.Tasks.Task.Run(() => { File.WriteAllBytes(made + ".new", Media.Png(w, h, rgba)); File.Move(made + ".new", made, true); }));
	}
	/// The sounds whose names stand in the code are made beside the reading, in a folder of their own: which of them are needed shows later.
	readonly Dictionary<string, (string At, System.Threading.Tasks.Task<string> Why)> early = new(); string Aside => Path.Combine(to, "..", "sounds");
	public void EarlySounds(string source)
	{
		// From an earlier try.
		if (Directory.Exists(Path.Combine(to, "Sounds"))) return;
		var gate = new System.Threading.SemaphoreSlim(Environment.ProcessorCount);
		foreach (string path in Regex.Matches(source, "\"" + Regex.Escape(Mod.Name) + "/([^\"\\\\\\n]+)\"").Select(m => m.Groups[1].Value).Distinct())
			foreach (string end in new[] { ".ogg", ".wav", ".mp3" })
				if (Mod.Files.ContainsKey(path + end))
				{
					string at = Path.Combine(Aside, early.Count + ".wav");
					early[path + end] = (at, System.Threading.Tasks.Task.Run(async () => { await gate.WaitAsync(); try { return Media.Wav(Mod.Files[path + end], end, at); } finally { gate.Release(); } })); break;
				}
	}
	string Ready(string path, byte[] b, string end, string wav)
	{
		if (!early.TryGetValue(path, out var e)) return Media.Wav(b, end, wav); if (e.Why.Result is { } why) return why;
		Directory.CreateDirectory(Path.GetDirectoryName(wav)); File.Move(e.At, wav); return null;
	}
	/// Nothing is under way any more.
	public void Finish() { System.Threading.Tasks.Task.WaitAll(early.Values.Select(e => e.Why).Concat(pressing).ToArray()); if (Directory.Exists(Aside)) Directory.Delete(Aside, true); }
	readonly Dictionary<string, Named> sounds = new();
	Named Sound(string path)
	{
		if (sounds.TryGetValue(path, out var known)) return known;
		foreach (string end in new[] { ".ogg", ".wav", ".mp3" })
			if (Mod.Files.TryGetValue(path + end, out byte[] b))
			{
				string n = Snake(path[(path.LastIndexOf('/') + 1)..]); while (sounds.Values.Any(v => v?.Key == Name + ":" + n)) n += "2";
				string wav = Path.Combine(to, "Sounds", n + ".wav"); string why = File.Exists(wav) ? null : Ready(path + end, b, end, wav); if (why != null) { Report.Miss(path + end, why); return sounds[path] = null; }
				Report.Did("sounds"); return sounds[path] = new(Name + ":" + n);
			}
		Report.Miss(path, "this sound is not in the mod"); return sounds[path] = null;
	}

	public void Content()
	{
		// One thing written in a way nobody thought of must not cost the others.
		void Try(INamedTypeSymbol t, Action read) { try { read(); } catch (Exception e) when (e is not OutOfMemoryException) { Report.Miss(Where(t), "the translator does not understand it: " + e.Message); if (Environment.GetEnvironmentVariable("TRS_WHY") != null) Console.Error.WriteLine(Where(t) + ": " + e); } }
		foreach (var t in things.Where(t => Kind(t) == "ModConfig")) Try(t, () => Config(t)); try { ReadHouses(); } catch (Exception e) when (e is not OutOfMemoryException) { Report.Miss("the buildings", e.Message); } try { Tweaks(); } catch (Exception e) when (e is not OutOfMemoryException) { Report.Miss("the changes of vanilla's items", e.Message); } try { Keys(); } catch (Exception e) when (e is not OutOfMemoryException) { Report.Miss("the keys", e.Message); }
		int at = 0;
		foreach (var t in things.Where(t => Kind(t) != "ModConfig" && (JustThese == null || JustThese.Contains(t.Name))).OrderBy(t => Kind(t) is "ModTile" or "ModPylon" or "ModWall" or "DamageClass" ? 0 : Kind(t) is "ModNPC" or "GlobalNPC" ? 2 : 1)) Try(t, () => {
			Program.Part(0.35 + 0.25 * at++ / things.Count, $"values and pictures: {t.Name} ({at} of {things.Count})");
			switch (Kind(t)) { case "ModItem": Item(t); if (Names.TryGetValue(t, out string bagged) && Own(t, "ModifyItemLoot") is { } inBag) { inFile.Add(inBag); Loot(inBag, "from", Name + ":" + bagged, null, new()); } break; case "ModProjectile": Shot(t); break; case "ModNPC": Npc(t); break; case "ModBuff": Buff(t); break; case "ModBiome": Biome(t); break; case "ModMount": Mount(t); break; case "ModPrefix": Prefix(t); break; case "GlobalNPC" when Own(t, "ModifyShop") is { IsOverride: true } sells: inFile.Add(sells); Shop(sells, null); break; case "ModPlayer" or "Mod" or "ModSystem" or "GlobalTile" or "GlobalNPC" or "GlobalProjectile" or "GlobalItem" or "GlobalBuff" or "ModCommand": break; case "GlobalWall" when RunsWhole: break; case "ModType" when Sole(t): break; case "DamageClass": Class(t); break; case "ModTile": Tile(t); break; case "ModPylon": Pylon(t); break; case "ModWall": Wall(t); break; default: if (!RunsBoth || Kind(t) is not ("ModTileEntity" or "ModTexturedType")) Report.Miss(t.Name, Kind(t) + ": this kind of class is not translated yet"); break; } });
		if (JustThese != null) return;
		foreach (var t in things) { if (Kind(t) == "GlobalItem" && Own(t, "ModifyItemLoot") is { } bags) Try(t, () => LootOfAll(bags, "from")); if (Kind(t) == "GlobalNPC" && Own(t, "ModifyGlobalLoot") is { } every) Try(t, () => { inFile.Add(every); Loot(every, "npc", "all", null, new()); }); if (Kind(t) == "GlobalNPC" && Own(t, "ModifyNPCLoot") is { } falls) Try(t, () => LootOfAll(falls, "npc")); if (Kind(t) == "ModPlayer" && Own(t, "AddStartingItems") is { } first) Try(t, () => Starts(first)); }
		foreach (var t in things.Where(t => Kind(t) != "ModPlayer" || Own(t, "AddRecipes") != null)) if (Own(t, "AddRecipes") is { } m) Try(t, () => Recipes(t, m));
		foreach (var x in shimmers) Add("recipes.toml", "shimmer", x);
		foreach (var tree in C.SyntaxTrees) foreach (var d in tree.GetRoot().DescendantNodes().OfType<Microsoft.CodeAnalysis.CSharp.Syntax.MethodDeclarationSyntax>().Where(d => d.ParameterList.Parameters.Count == 0 && d.Modifiers.ToString().Contains("static") && d.ToString().Contains("ShimmerTransformToItem")).ToList()) if (Model(tree).GetDeclaredSymbol(d) is IMethodSymbol { ReturnsVoid: true } m) Try(m.ContainingType, () => Shimmers(m));
	}

	static readonly Dictionary<string, string> ItemValues = new()
	{
		["width"] = "width", ["height"] = "height", ["damage"] = "damage", ["useTime"] = "use_time", ["useAnimation"] = "use_animation", ["knockBack"] = "knock_back", ["crit"] = "crit", ["mana"] = "mana", ["value"] = "value", ["rare"] = "rare", ["maxStack"] = "max_stack",
		["defense"] = "defense", ["healLife"] = "heal_life", ["healMana"] = "heal_mana", ["pick"] = "pick", ["axe"] = "axe", ["hammer"] = "hammer", ["shootSpeed"] = "shoot_speed", ["scale"] = "scale", ["lifeRegen"] = "life_regen", ["alpha"] = "alpha", ["reuseDelay"] = "reuse_delay",
		["tileBoost"] = "tile_boost", ["fishingPole"] = "fishing_pole", ["bait"] = "bait", ["manaIncrease"] = "mana_increase", ["ArmorPenetration"] = "armor_penetration", ["buffTime"] = "buff_time", ["autoReuse"] = "auto_reuse", ["useTurn"] = "use_turn", ["consumable"] = "consumable", ["channel"] = "channel",
		["noMelee"] = "no_melee", ["noUseGraphic"] = "no_use_graphic", ["potion"] = "potion", ["accessory"] = "accessory", ["vanity"] = "vanity",
		["expert"] = "expert", ["sentry"] = "sentry", ["notAmmo"] = "not_ammo",
	};
	// What an item of tModLoader is before its SetDefaults, where the one it is `like` may be something else.
	static readonly (string, object)[] ItemBlank = { ("damage", 0), ("crit", 0), ("mana", 0), ("value", 0), ("rare", 0), ("max_stack", 1), ("defense", 0), ("heal_life", 0), ("heal_mana", 0), ("pick", 0), ("axe", 0), ("hammer", 0), ("shoot_speed", 0.0), ("knock_back", 0.0), ("scale", 1.0), ("auto_reuse", false), ("use_turn", false),
		("consumable", false), ("channel", false), ("no_melee", false), ("no_use_graphic", false), ("potion", false), ("accessory", false), ("vanity", false) };
	static readonly (string End, string Like)[] Worn = { ("_Head", "CopperHelmet"), ("_Body", "CopperChainmail"), ("_Legs", "CopperGreaves") };

	string Like(INamedTypeSymbol t, Dictionary<string, object> v, bool staff)
	{
		long N(string k) => v.GetValueOrDefault(k) is { } x and not (Named or string or bool) ? Convert.ToInt64(x) : 0; bool B(string k) => v.GetValueOrDefault(k) is true;
		string of = (v.GetValueOrDefault("DamageType") as Named)?.Key ?? "";
		if (N("ammo") > 0 && ids["ItemID"].TryGetValue(N("ammo"), out string kind)) return kind;
		if (B("accessory")) return "Shackle";
		if (N("pick") > 0) return "CopperPickaxe"; if (N("axe") > 0) return "CopperAxe"; if (N("hammer") > 0) return "CopperHammer";
		switch (N("useStyle"))
		{
			case 1: return !B("noMelee") ? "CopperBroadsword" : B("consumable") ? "Shuriken" : "WandofSparking";
			case 2: return "Mushroom"; case 9: return "LesserHealingPotion"; case 4: return "SuspiciousLookingEye"; case 3 or 13: return "CopperShortsword";
			case 5: return N("useAmmo") switch { 40 => "WoodenBow", 97 => "FlintlockPistol", 23 => "Flamethrower", 283 => "Blowpipe", 771 => "RocketLauncher", 75 => "StarCannon", 949 => "SnowballCannon", 931 => "FlareGun", 1836 => "StakeLauncher", 780 => "Clentaminator", _ => staff ? "AmethystStaff" : of == "Ranged" ? "FlintlockPistol" : "WaterBolt" };
			case 0: return "Lens";
		}
		Report.Note(t.Name, "useStyle " + N("useStyle") + " is held like vanilla's book"); return "WaterBolt";
	}

	void Item(INamedTypeSymbol t)
	{
		concrete = t; meant = new(SymbolEqualityComparer.Default); for (var up = t; up != null; up = up.BaseType) if (up.IsGenericType) for (int n = 0; n < up.TypeArguments.Length; n++) meant[up.OriginalDefinition.TypeParameters[n]] = up.TypeArguments[n]; var v = Values(Own(t, "SetDefaults"), "Item", out object copied); var s = Values(Own(t, "SetStaticDefaults"), "Item", out _); string name = Names[t];
		var o = new Table { ["name"] = name }; string worn = Worn.Select(w => w.End).FirstOrDefault(e => Mod.Files.ContainsKey(t.ToDisplayString().Split('.', 2).Last().Replace('.', '/') + e + ".rawimg"));
		string like = copied != null ? Vanilla("ItemID", copied) : null; if (like?.Contains(':') == true) { Report.Miss(t.Name, "a copy of another item of the mod"); like = null; }
		o["like"] = like ?? (worn != null ? Worn.First(w => w.End == worn).Like : Like(t, v, s.GetValueOrDefault("[staff]") is true)); Titles(o, t, "Items"); Picture(t, name);
		if (worn != null && Picture(t, name + "_worn", worn) != null) o["worn"] = name + "_worn";
		foreach (var (k, x) in v)
			if (k == "rare" && x is Named) { o["rare"] = 11; Report.Note(t.Name, "its rarity " + Table.Text(x) + " is shown as vanilla's highest"); } else if (k == "DamageType" && x is Named { Key: var own } && own.Contains(':') && Names.Any(q => Name + ":" + q.Value == own && Kind(q.Key) == "DamageClass")) { o["class"] = own; OfKind("ITEM", own, Names[t]); string l = own.Contains("melee") ? "melee" : own.Contains("magic") ? "magic" : own.Contains("summon") ? "summon" : "ranged"; foreach (string d in new[] { "melee", "ranged", "magic", "summon" }) o[d] = d == l; }
			else if (k == "[ShimmerTransformToItem]" && Shimmered(t, x)) { }
			else if (ItemValues.TryGetValue(k, out string n)) o[n] = x;
			else switch (k)
			{
				case "placeStyle": if (Convert.ToInt64(x) is > 0 and <= 10000) o["place_style"] = x; break; case "createTile" or "createWall": { string what2 = k == "createTile" ? "tile" : "wall"; if (x is Named { Key: var put }) { if (!Gone.Contains(what2 + ":" + put[(put.IndexOf(':') + 1)..])) o["places"] = put; else Report.Miss(t.Name + ".SetDefaults", "it places what is left out: " + put); } else if (Convert.ToInt64(x) >= 0) Report.Miss(t.Name + ".SetDefaults", "it places a tile of vanilla, " + x); break; } case "useStyle" or "useAmmo" or "holdStyle" or "ammo": break;
				case "master": break;
				case "DamageType":
					string c = ((Named)x).Key; foreach (string d in new[] { "melee", "ranged", "magic", "summon" }) o[d] = c.StartsWith(d, StringComparison.OrdinalIgnoreCase); if (c is "SummonMeleeSpeed") Report.Note(t.Name, "a whip counts as a summon weapon only"); if (c is "Default" or "Generic" or "Throwing") Report.Note(t.Name, "the kind of damage " + c + " is none here"); break;
				case "shoot": if (Vanilla("ProjectileID", x) is { } p) o["shoot"] = p.Contains(':') ? p : x; break;
				case "buffType": if (Vanilla("BuffID", x) is { } b) if (b.Contains(':')) o["buff"] = b; else o["buff_type"] = x; break;
				case "UseSound": o["use_sound"] = x; break; case "mountType" when x is Named { Key: var ridden } && !Gone.Contains("mount:" + ridden[(ridden.IndexOf(':') + 1)..]): o["mount"] = ridden; break;
				default: Report.Miss(t.Name + ".SetDefaults", k + " = " + Table.Text(x) + ": the port has no such value of an item"); break;
			}
		if (copied == null) foreach (var (k, x) in ItemBlank) o.Default(k, x);
		if (KindLists.Of("item", s) is { } lists) o["sets"] = lists; if (s.Remove("ResearchUnlockCount", out var many) && many is int or long) o["research"] = many;
		foreach (string k in new[] { "frames", "frame_time", "frames_back" }) if (s.Remove(k, out var moves)) o[k] = moves; if (Own(t, "HoldoutOffset") is { } held && Body(held) is { } hb && hb.DescendantsAndSelf().OfType<IReturnOperation>().ToList() is { Count: 1 } hr && Bare(hr[0].ReturnedValue) is IObjectCreationOperation { Type.Name: "Vector2", Arguments: { Length: 2 } at2 } && Value(at2[0].Value) is { } right && Value(at2[1].Value) is { } down && right is not (string or bool or Named) && down is not (string or bool or Named)) { inFile.Add(held); o["hold"] = new Plain($"[{(int)Convert.ToDouble(right)}, {(int)Convert.ToDouble(down)}]"); } if (v.Remove("master", out var hard) && hard is true) o["rare"] = -13;
		foreach (var (k, x) in s) if (k is not "[staff]" && !(k == "[ShimmerTransformToItem]" && Shimmered(t, x))) Report.Miss(t.Name + ".SetStaticDefaults", k + " = " + Table.Text(x));
		Add("items.toml", "item", o); Report.Did("items"); if (Own(t, "IsArmorSet") is { } worn2 && Own(t, "UpdateArmorSet") is { } does) ArmorSet(t, worn2, does);
	}
	/// Sets of armor, by the name of the item that says so.
	readonly HashSet<string> sets = new();
	void ArmorSet(INamedTypeSymbol t, IMethodSymbol m, IMethodSymbol does)
	{
		var at = new Dictionary<int, List<string>>(); inFile.Add(m); if (Body(m) is not { } b) return; bool Not(IBinaryOperation x) => x.OperatorKind == BinaryOperatorKind.NotEquals;
		foreach (var x in b.DescendantsAndSelf().OfType<IBinaryOperation>().Where(x => x.OperatorKind is BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals)) if (Bare(x.LeftOperand) is IMemberReferenceOperation { Member.Name: "type", Instance: IParameterReferenceOperation { Parameter.Ordinal: var n } }) { if (Value(x.RightOperand) is { } v && Vanilla("ItemID", v) is { } id) { if (!at.TryGetValue(n, out var l)) at[n] = l = new(); if (!l.Contains(id)) l.Add(id); } else { Report.Miss(Where(m), "a set with something that is not known: " + Short(x.Syntax)); return; } }
		int own = Mod.Files.ContainsKey(t.ToDisplayString().Split('.', 2).Last().Replace('.', '/') + "_Head.rawimg") ? 0 : 1; if (!at.ContainsKey(own)) at[own] = new() { Name + ":" + Names[t] }; if (at.Count < 2) { Report.Miss(Where(m), "a set that is not told by its parts"); return; }
		var o = new Table { ["name"] = Names[t] }; foreach (var (n, k) in new[] { (0, "head"), (1, "body"), (2, "legs") }) if (at.TryGetValue(n, out var l)) o[k] = new Plain("[" + string.Join(", ", l.Select(Table.Text)) + "]"); if (Text(t, "Items", "SetBonus") is { Length: > 0 } s) o["bonus"] = Media.Plain(s); Add("equipment.toml", "set", o); if (!Gone.Contains("set:" + Names[t])) sets.Add(Names[t]); Report.Did("sets of armor");
	}

	static readonly Dictionary<string, string> ShotValues = new() { ["width"] = "width", ["height"] = "height", ["penetrate"] = "penetrate", ["timeLeft"] = "time_left", ["extraUpdates"] = "extra_updates", ["ArmorPenetration"] = "armor_penetration", ["light"] = "light", ["tileCollide"] = "tile_collide", ["ignoreWater"] = "ignore_water", ["friendly"] = "friendly", ["hostile"] = "hostile", ["usesLocalNPCImmunity"] = "uses_local_npc_immunity", ["localNPCHitCooldown"] = "local_npc_hit_cooldown" };
	/// Whose class says so moves by its own code only.
	public readonly HashSet<INamedTypeSymbol> Moves = new(SymbolEqualityComparer.Default);
	string Mover(INamedTypeSymbol t, Dictionary<string, object> v, object copied, string ids, Dictionary<long, string> styles, string none)
	{
		long style = v.GetValueOrDefault("aiStyle") is { } a and not Named ? Convert.ToInt64(a) : 0; object of = v.GetValueOrDefault("AIType") ?? v.GetValueOrDefault("AnimationType") ?? copied; string like = Vanilla(ids, of);
		// -1 is "none" (the ids below 0 are only other sizes).
		if (like?.Contains(':') == true || of is not (null or Named or string or bool) && Convert.ToInt64(of) <= 0) like = null;
		if (style <= 0 && v.GetValueOrDefault("AIType") == null && copied == null) { Moves.Add(t); return like ?? none; }
		if (like == null && !styles.TryGetValue(style, out like)) { Report.Miss(t.Name, "aiStyle " + style + ": no example of vanilla known for it"); Moves.Add(t); return none; }
		return like;
	}
	/// What the files have no place for, but the code can reach, is set when it is seen for the first time.
	/// What `SetDefaults` does besides giving fixed values: tried as code that runs once for each.
	readonly Dictionary<INamedTypeSymbol, List<IOperation>> rest = new(SymbolEqualityComparer.Default);
	readonly Dictionary<INamedTypeSymbol, string> births = new(SymbolEqualityComparer.Default);
	bool AtBirth(INamedTypeSymbol t, string what, string k, object x)
	{
		if (k is "aiStyle" or "type" or "DamageType" || x is Named or string) return false; if (what == "Projectile" && k == "netImportant") return true; string m = what.ToLowerInvariant();
		if (k is not ("alpha" or "scale" or "hide" or "friendly" or "rotation" or "spriteDirection") || !Things[what].TryGetValue(k, out var f))
		{
			if (k == "MaxUpdates" && what == "Projectile") { births[t] = births.GetValueOrDefault(t) + $"Projectile(p).put(projectile::EXTRA_UPDATES, {Convert.ToInt32(x) - 1}); "; return true; } if (k == "Opacity") { births[t] = births.GetValueOrDefault(t) + $"{(what == "NPC" ? "Npc" : what)}(p).put({m}::ALPHA, {(int)((1 - Convert.ToDouble(x)) * 255)}); "; return true; }
			if (!Wide(m).TryGetValue(k.ToLowerInvariant(), out var parts) || !parts.TryGetValue("", out string number)) return false; births[t] = births.GetValueOrDefault(t) + $"{(what == "NPC" ? "Npc" : what)}(p).tell({m}::{number}, {(x is bool y ? y ? "1.0" : "0.0" : Table.Text(Convert.ToDouble(x)))}); "; return true;
		}
		string on = what == "NPC" ? "Npc" : what; births[t] = births.GetValueOrDefault(t) + (x is bool b ? $"{on}(p).put({what.ToLowerInvariant()}::{f.Item1}, {(b ? "true" : "false")}); " : f.Item2 == 'f' ? $"{on}(p).set({what.ToLowerInvariant()}::{f.Item1}, {Table.Text(Convert.ToDouble(x))}); " : $"{on}(p).put({what.ToLowerInvariant()}::{f.Item1}, {x}); "); return true;
	}
	void Shot(INamedTypeSymbol t)
	{
		concrete = t; var v = Values(Own(t, "SetDefaults"), "Projectile", out object copied); var s = Values(Own(t, "SetStaticDefaults"), "Projectile", out _); string name = Names[t];
		var o = new Table { ["name"] = name, ["like"] = Mover(t, v, copied, "ProjectileID", new() { [1] = "WoodenArrowFriendly", [2] = "Shuriken", [3] = "EnchantedBoomerang", [16] = "Bomb", [19] = "Spear", [28] = "FrostBlastFriendly" }, "WoodenArrowFriendly") }; Titles(o, t, "Projectiles");
		var size = Picture(t, name + "_projectile"); int frames = s.GetValueOrDefault("[projFrames]") is { } f ? Convert.ToInt32(f) : 1; if (size is { } high0 && high0.Item2 < frames) frames = 1; if (frames > 1 && size != null) o["frames"] = frames;
		foreach (var (k, x) in v)
			if (ShotValues.TryGetValue(k, out string n)) o[n] = x; else if (k == "DamageType" && x is Named of) { if (of.Key.Contains(':')) OfKind("PROJECTILE", of.Key, name); string l = of.Key.Contains("elee") ? "MELEE" : of.Key.Contains("agic") && !of.Key.Contains("ummon") ? "MAGIC" : of.Key.Contains("ang") || of.Key.Contains(':') && !of.Key.Contains("ummon") ? "RANGED" : null; if (l != null) births[t] = births.GetValueOrDefault(t) + $"Projectile(p).put(projectile::{l}, true); "; } else if (!(k == "arrow" && ((string)o["like"]).Contains("Arrow")) && !AtBirth(t, "Projectile", k, x) && k is not ("aiStyle" or "AIType" or "DamageType")) Report.Miss(t.Name + ".SetDefaults", k + " = " + Table.Text(x) + ": the port has no such value of a projectile");
		if (copied == null) foreach (var (k, x) in new (string, object)[] { ("penetrate", 1), ("time_left", 3600), ("tile_collide", true), ("friendly", false), ("hostile", false) }) o.Default(k, x);
		if (Trail(t, s) is { } tail) o["trail"] = tail; if (KindLists.Of("projectile", s) is { } lists) o["sets"] = lists; foreach (var (k, x) in s) if (k is not ("[projFrames]" or "[TrailingMode]" or "[TrailCacheLength]")) Report.Miss(t.Name + ".SetStaticDefaults", k + " = " + Table.Text(x));
		Add("projectiles.toml", "projectile", o); Report.Did("projectiles");
	}

	/// Which old places it remembers, and how many: `ProjectileID.Sets.TrailingMode[Type]` and `TrailCacheLength[Type]`.
	readonly Dictionary<ISymbol, (int Mode, int Long)> trails = new(SymbolEqualityComparer.Default);
	Plain Trail(INamedTypeSymbol t, Dictionary<string, object> s)
	{
		if (!s.TryGetValue("[TrailingMode]", out var mode) & !s.TryGetValue("[TrailCacheLength]", out var many)) return null; var d = trails[t] = (Convert.ToInt32(mode ?? -1), Convert.ToInt32(many ?? 10)); return new Plain($"[{d.Item1}, {d.Item2}]");
	}
	static readonly Dictionary<string, string> NpcValues = new() { ["width"] = "width", ["height"] = "height", ["boss"] = "boss", ["lifeMax"] = "life_max", ["damage"] = "damage", ["defense"] = "defense", ["knockBackResist"] = "knock_back_resist", ["HitSound"] = "hit_sound", ["DeathSound"] = "death_sound", ["BannerItem"] = "banner", ["value"] = "value", ["npcSlots"] = "npc_slots", ["rarity"] = "rarity", ["lavaImmune"] = "lava_immune", ["noGravity"] = "no_gravity", ["noTileCollide"] = "no_tile_collide", ["dontTakeDamage"] = "dont_take_damage" };
	void Npc(INamedTypeSymbol t)
	{
		concrete = t; var v = Values(Own(t, "SetDefaults"), "NPC", out object copied); var s = Values(Own(t, "SetStaticDefaults"), "NPC", out _); string name = Names[t];
		var o = new Table { ["name"] = name, ["like"] = Mover(t, v, copied, "NPCID", new() { [1] = "BlueSlime", [2] = "DemonEye", [3] = "Zombie", [14] = "CaveBat", [7] = "Guide" }, "BlueSlime") }; Titles(o, t, "NPCs"); Text(t, "NPCs", "DisplayName");
		var size = Picture(t, name + "_npc"); if (t.GetAttributes().Any(x => x.AttributeClass?.Name.StartsWith("AutoloadBossHead") == true)) Picture(t, name + "_head", "_Head_Boss"); int frames = s.GetValueOrDefault("[npcFrameCount]") is { } f ? Convert.ToInt32(f) : 1; if (size is { } high1 && high1.Item2 < frames * 8) frames = 1;
		// Without npcFrameCount its FindFrame cuts the sheet itself: as many as its height goes into it.
		if (size is { } own && !s.ContainsKey("[npcFrameCount]") && Own(t, "FindFrame") != null && v.GetValueOrDefault("height") is int tall && tall >= 16 && own.Item2 > tall && own.Item2 % tall == 0) { frames = own.Item2 / tall; Report.Note(t.Name, $"it names no number of pictures; its sheet holds {frames} of its height"); }
		// Its PreDraw may take the column out of the number of the picture: column after column, each as many as npcFrameCount says.
		if (size is { } sheet && frames > 1 && Own(t, "PreDraw")?.DeclaringSyntaxReferences.FirstOrDefault()?.GetSyntax().ToString() is { } drawn && ByColumn.Match(drawn) is { Success: true } cut) columned[t] = (sheet.Item1 / int.Parse(cut.Groups[1].Value), frames);
		if (size != null && !v.ContainsKey("AnimationType")) { o["frames"] = frames; if (frames > 1) { o["frame_time"] = 8;  } }
		// It moves as the one of its AnimationType, but its sheet is cut by its own number.
		else if (size != null && s.ContainsKey("[npcFrameCount]")) o["frames"] = frames;
		foreach (var (k, x) in v)
		{
			if (k == "BannerItem" && !(x is Named { Key: var bk } && bk.Contains(':'))) continue; if (NpcValues.TryGetValue(k, out string n)) o[n] = x; else if (!AtBirth(t, "NPC", k, x) && k is not ("aiStyle" or "AIType" or "AnimationType" or "townNPC")) Report.Miss(t.Name + ".SetDefaults", k + " = " + Table.Text(x) + ": the port has no such value of an NPC");
		}
		if (copied == null) foreach (var (k, x) in new (string, object)[] { ("no_gravity", false), ("no_tile_collide", false), ("knock_back_resist", 1.0), ("value", 0.0), ("defense", 0), ("damage", 0) }) o.Default(k, x);
		if (v.GetValueOrDefault("townNPC") is true) Townsperson(t, o, s);
		if (Trail(t, s) is { } tail) o["trail"] = tail; if (KindLists.Of("npc", s) is { } lists) o["sets"] = lists; foreach (var (k, x) in s) if (k is not ("[npcFrameCount]" or "[TrailingMode]" or "[TrailCacheLength]")) Report.Miss(t.Name + ".SetStaticDefaults", k + " = " + Table.Text(x));
		if (Own(t, "SpawnChance") is { } c && Spawns(c) is { } where) o["spawn"] = where;
		Add("npcs.toml", "npc", o); Report.Did("NPCs"); if (Own(t, "ModifyNPCLoot") is { } l) Drops(t, l); if (Own(t, "BossLoot") is { } heals) Potion(t, heals);
	}

	static readonly Dictionary<string, string> Places = new() { ["Overworld"] = "\"surface\"", ["OverworldDay"] = "\"forest\", \"day\"", ["OverworldDaySlime"] = "\"forest\", \"day\"", ["OverworldNight"] = "\"forest\", \"night\"", ["OverworldNightMonster"] = "\"forest\", \"night\"", ["Underground"] = "\"underground\"", ["Cavern"] = "\"cavern\"", ["Underworld"] = "\"underworld\"",
		["Corruption"] = "\"corruption\"", ["Crimson"] = "\"crimson\"", ["Dungeon"] = "\"dungeon\"", ["SurfaceJungle"] = "\"jungle\", \"surface\"", ["UndergroundJungle"] = "\"jungle\", \"underground\"", ["OverworldHallow"] = "\"hallow\", \"surface\"", ["Ocean"] = "\"beach\"", ["Sky"] = "\"sky\"", ["SolarEclipse"] = "\"eclipse\"" };
	readonly HashSet<IMethodSymbol> inFile = new(SymbolEqualityComparer.Default);
	/// `return SpawnCondition.OverworldDaySlime.Chance * 0.2f;` as a line of the file. Its weight against vanilla's one becomes a chance.
	Plain Spawns(IMethodSymbol m)
	{
		var r = Statements(Body(m)).ToList(); if (r.Count != 1 || r[0] is not IReturnOperation { ReturnedValue: { } e }) return null;
		double much = 1; e = Bare(e);
		if (e is IBinaryOperation { OperatorKind: BinaryOperatorKind.Multiply } b) { if (Value(b.RightOperand) is { } x) { much = Convert.ToDouble(x); e = Bare(b.LeftOperand); } else if (Value(b.LeftOperand) is { } y) { much = Convert.ToDouble(y); e = Bare(b.RightOperand); } }
		if (e is not IPropertyReferenceOperation { Property.Name: "Chance" } p || Bare(p.Instance) is not IFieldReferenceOperation f || !Places.TryGetValue(f.Field.Name, out string where) || much <= 0) return null;
		inFile.Add(m); Report.Note(Where(m), "how often it appears is close to, not the same as in tModLoader");
		return new Plain($"{{ chance = [{Math.Max(1, (int)Math.Round(much / (1 + much) * 1000))}, 1000], where = [{where}] }}");
	}
	void Drops(INamedTypeSymbol t, IMethodSymbol m) => Loot(m, "npc", Name + ":" + Names[t], null, new());

	void Buff(INamedTypeSymbol t)
	{
		var s = Values(Own(t, "SetStaticDefaults"), "", out _); string name = Names[t]; bool bad = s.GetValueOrDefault("[debuff]") is true;
		var o = new Table { ["name"] = name, ["like"] = bad ? "Slow" : "Swiftness" }; Titles(o, t, "Buffs"); Picture(t, name + "_buff"); o["debuff"] = bad; o["no_save"] = s.GetValueOrDefault("[buffNoSave]") is true; o["no_time"] = s.GetValueOrDefault("[buffNoTimeDisplay]") is true;
		if (KindLists.Of("buff", s) is { } lists) o["sets"] = lists;
		foreach (var (k, x) in s) if (k is not ("[debuff]" or "[buffNoSave]" or "[buffNoTimeDisplay]")) Report.Miss(t.Name + ".SetStaticDefaults", k + " = " + Table.Text(x));
		Add("buffs.toml", "buff", o); Report.Did("buffs");
	}

	// The item that puts up what recipes are made at, by the tile's number.
	static readonly Dictionary<long, string> Stations = new() { [18] = "WorkBench", [16] = "IronAnvil", [17] = "Furnace", [134] = "MythrilAnvil", [133] = "AdamantiteForge", [77] = "Hellforge", [26] = "DemonAltar", [106] = "Sawmill", [86] = "Loom", [101] = "Bookcase", [94] = "Keg", [96] = "CookingPot", [114] = "TinkerersWorkshop", [125] = "CrystalBall",
		[355] = "AlchemyTable", [412] = "LunarCraftingStation", [13] = "Bottle", [14] = "WoodenTable", [283] = "HeavyWorkBench", [228] = "DyeVat", [247] = "Autohammer", [243] = "ImbuingStation", [220] = "Solidifier", [300] = "BoneWelder", [302] = "GlassKiln", [305] = "SkyMill", [306] = "IceMachine", [303] = "LihzahrdFurnace", [218] = "MeatGrinder", [304] = "LivingLoom" };
	// An item of each group; any other of it will do.
	static readonly Dictionary<string, string> Groups = new() { ["Wood"] = "Wood", ["IronBar"] = "IronBar", ["Sand"] = "SandBlock", ["Fragment"] = "FragmentSolar", ["Fruit"] = "Apple" };
	/// Groups of the mod's own and of tModLoader's: a recipe for each.
	static readonly Dictionary<string, string[]> Choices = new() { ["AnyStoneBlock"] = new[] { "StoneBlock", "EbonstoneBlock", "CrimstoneBlock", "PearlstoneBlock" }, ["AnyMythrilBar"] = new[] { "MythrilBar", "OrichalcumBar" }, ["AnyGoldBar"] = new[] { "GoldBar", "PlatinumBar" }, ["AnyAdamantiteBar"] = new[] { "AdamantiteBar", "TitaniumBar" }, ["AnyCopperBar"] = new[] { "CopperBar", "TinBar" }, ["AnySilverBar"] = new[] { "SilverBar", "TungstenBar" }, ["AnyIceBlock"] = new[] { "IceBlock", "PurpleIceBlock", "RedIceBlock", "PinkIceBlock" }, ["Boss2Material"] = new[] { "ShadowScale", "TissueSample" }, ["AnyGoldCrown"] = new[] { "GoldCrown", "PlatinumCrown" }, ["AnyEvilBar"] = new[] { "DemoniteBar", "CrimtaneBar" }, ["AnyCobaltBar"] = new[] { "CobaltBar", "PalladiumBar" }, ["AnyQuiver"] = new[] { "MagicQuiver", "MoltenQuiver", "StalkersQuiver" }, ["LunarPickaxe"] = new[] { "SolarFlarePickaxe", "VortexPickaxe", "NebulaPickaxe", "StardustPickaxe" }, ["LunarHamaxe"] = new[] { "LunarHamaxeSolar", "LunarHamaxeVortex", "LunarHamaxeNebula", "LunarHamaxeStardust" }, ["HardmodeForge"] = new[] { "AdamantiteForge", "TitaniumForge" } };
	class Making { public readonly List<string[]> Any = new(); public object Result; public object Many = 1; public List<string> With = new(), Groups = new(), Near = new(); public string Station, Lost; public List<string> Worlds = new(); public readonly List<Table> Rows = new(); public bool Alone; }
	void Recipes(INamedTypeSymbol t, IMethodSymbol m, List<IOperation> only = null)
	{
		var locals = new Dictionary<ILocalSymbol, Making>(SymbolEqualityComparer.Default); var all = new List<Table>();
		Making Of(IOperation o)
		{
			o = Bare(o); if (o is ILocalReferenceOperation l) return locals.GetValueOrDefault(l.Local);
			if (o is not IInvocationOperation i) return null;
			var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => Value(x.Value)).ToList(); string f = i.TargetMethod.Name;
			if (f == "CreateRecipe") return new() { Result = new Named(Name + ":" + Names[t]), Many = a[0] };
			if (f == "Create") return new() { Result = a[0], Many = a[1] };
			var r = Of(i.Instance ?? i.Arguments.FirstOrDefault()?.Value); if (r == null) return null;
			void Lose(string why) => r.Lost ??= why;
			object T() => i.TargetMethod.TypeArguments.Length == 1 ? Key(i.TargetMethod.TypeArguments[0]) is { } n ? new Named(n) : null : a[0];
			switch (f)
			{
				case "AddIngredient": string item = Vanilla("ItemID", i.Arguments.Select(x => Bare(x.Value).ConstantValue).FirstOrDefault(x => x.HasValue && x.Value is string).Value is string of ? ByClass("ModItem", of) : T()); if (item == null || a[^1] == null) Lose(Short(i.Syntax)); else r.With.Add($"[\"{item}\", {a[^1]}]"); break;
				case "AddRecipeGroup":
					ReadGroups(); string g = a[0] as string ?? (a[0] as Named)?.Key ?? (Bare(i.Arguments.Select(x => x.Value).FirstOrDefault(x => Bare(x) is IMemberReferenceOperation) ?? i) is IMemberReferenceOperation gm ? groupOf.GetValueOrDefault(gm.Member) : null); if (g != null && fed.Contains(g)) { r.With.Add($"[\"BowlofSoup\", {a[1]}]"); r.Groups.Add(FoodGroup(g)); break; } if (g != null && boxes.Contains(g)) { r.With.Add($"[\"Chest\", {a[1]}]"); r.Groups.Add(ChestGroup(g)); break; } if (g != null && placers.ContainsKey(g)) { r.With.Add($"[\"{placers[g].Top}\", {a[1]}]"); r.Groups.Add(PlacerGroup(g)); break; } if (g != null && groups.TryGetValue(g, out var own1) && own1.Length > 0) { r.With.Add($"[\"{own1[0]}\", {a[1]}]"); r.Groups.Add(OwnGroup(g)); break; } if (g != null && (groups.TryGetValue(g, out var any) || Choices.TryGetValue(g, out any))) { r.Any.Add(any.Select(x => $"[\"{x}\", {a[1]}]").ToArray()); break; } string one = g != null ? Groups.GetValueOrDefault(g) : null; if (one == null) Lose("the group " + Table.Text(a[0] ?? "?")); else { r.With.Add($"[\"{one}\", {a[1]}]"); r.Groups.Add(g); } break;
				case "AddTile": if (T() is Named { Key: var own } && own.StartsWith(Name + ":") && r.Station == null && !Gone.Contains("tile:" + own[(Name.Length + 1)..])) r.Station = own; else if (T() is int q && Stations.TryGetValue(q, out string st) && r.Station == null) r.Station = st; else Lose("the station " + Short(i.Syntax.ChildNodes().Last())); break;
				case "AddCondition":
					string near = Bare(i.Arguments[0].Value) is IFieldReferenceOperation c ? c.Field.Name switch { "NearWater" => "water", "NearLava" => "lava", "NearHoney" => "honey", "NearShimmer" => "shimmer", "InGraveyard" => "graveyard", "InSnow" => "snow", _ => null } : null; if (Regex.IsMatch(i.Arguments[0].Syntax.ToString(), "ArsenalTierGatedRecipe|SchematicRecipe")) { Report.Note(Where(m), "a recipe that has to be learned first is known from the start"); break; } if (i.Arguments[0].Syntax.ToString() switch { "Condition.NotRemixWorld" => "not_remix", "Condition.NotZenithWorld" => "not_zenith", "Condition.RemixWorld" => "remix", "Condition.ZenithWorld" => "zenith", "Condition.ForTheWorthyWorld" => "for_the_worthy", _ => null } is { } world) { r.Worlds.Add(world); break; } if (near == null) Lose("the condition " + Short(i.Arguments[0].Syntax)); else r.Near.Add(near); break;
				case "Register":
					string result = Vanilla("ItemID", r.Result); if (result == null) Lose("what it makes"); if (r.Many == null) Lose("how many it makes"); if (r.With.Count + r.Any.Count == 0) Lose("nothing it is made of");
					if (r.Lost != null) { Report.Miss(Where(m), "a recipe is left out: " + r.Lost); break; }
					var ways = r.Any.Aggregate(new List<List<string>> { r.With }, (l, x) => l.SelectMany(y => x.Select(z => y.Append(z).ToList())).Take(16).ToList()); foreach (var way in ways) { var w = new Table { ["result"] = result, ["stack"] = r.Many, ["ingredients"] = new Plain("[" + string.Join(", ", way) + "]") }; if (r.Groups.Count > 0) w["groups"] = new Plain("[" + string.Join(", ", r.Groups.Select(Table.Text)) + "]"); if (r.Station != null) w["station"] = r.Station is "AlchemyTable" ? "Bottle" : r.Station; if (r.Near.Count > 0) w["near"] = new Plain("[" + string.Join(", ", r.Near.Select(Table.Text)) + "]"); if (r.Worlds.Count > 0) w["worlds"] = new Plain("[" + string.Join(", ", r.Worlds.Select(Table.Text)) + "]"); if (r.Alone) w["decraft"] = false; r.Rows.Add(w);
					all.Add(w); } Report.Did("recipes"); break;
				case "DisableDecraft": r.Rows.ForEach(w => w["decraft"] = false); if (r.Rows.Count == 0) r.Alone = true; break; case "SortBeforeFirstRecipesOf" or "SortAfterFirstRecipesOf" or "SortBefore" or "SortAfter" or "AddOnCraftCallback" or "AddConsumeItemCallback" or "AddConsumeIngredientCallback" or "AddDecraftCondition" or "ApplyConditionsAsDecraftConditions": break; default: Lose(f); break;
			}
			return r;
		}
		if (only != null) only.ForEach(Do); else foreach (var s in Statements(Body(m))) Do(s);
		// What is said of a recipe after it is made belongs to it too.
		foreach (var w in all) Add("recipes.toml", "recipe", w);
		void Do(IOperation s)
		{
			switch (s)
			{
				case IExpressionStatementOperation { Operation: ISimpleAssignmentOperation { Target: ILocalReferenceOperation to } w } when ValuesOf(w.Value) is { } list: bound[to.Local] = list; return;
				case IExpressionStatementOperation e:
					if (Bare(e.Operation) is IInvocationOperation { TargetMethod: { IsStatic: true, DeclaringSyntaxReferences.Length: 1, Parameters.Length: 0 } more } && !SymbolEqualityComparer.Default.Equals(more, m) && more.DeclaringSyntaxReferences[0].GetSyntax().ToString() is var text) { if (text.Contains("Action<Recipe>") && Changes(t, more)) return; if (text.Contains("Recipe.Create(") && !text.Contains("Action<Recipe>") || more.Name.Contains("Recipe") && !more.Name.Contains("Edit")) { Recipes(t, more); return; } }
					if (Of(e.Operation) == null) Report.Miss(Where(m), "not a recipe: " + Short(s.Syntax)); return;
				case IVariableDeclarationGroupOperation d: foreach (var x in d.Declarations.SelectMany(y => y.Declarators)) { var v = x.GetVariableInitializer()?.Value; if (v != null && ValuesOf(v) is { } list) bound[x.Symbol] = list; else if (v != null && x.Symbol.Type.Name != "Recipe" && Value(v) is { } one) bound[x.Symbol] = one; else locals[x.Symbol] = v == null ? null : Of(v); } return;
				// The same for each of a list.
				case IForEachLoopOperation each when ValuesOf(each.Collection) is { } some && each.Locals.Length == 1: foreach (object v in some) { bound[each.Locals[0]] = v; foreach (var x in Statements(each.Body)) Do(x); } return;
				case IForLoopOperation { Condition: IBinaryOperation { OperatorKind: BinaryOperatorKind.LessThan, LeftOperand: var li, RightOperand: var ri }, Locals: { Length: 1 } ls } count when Bare(li) is ILocalReferenceOperation && Bare(ri) is IPropertyReferenceOperation { Property.Name: "Length", Instance: { } of } && ValuesOf(of) is { } some: for (long n = 0; n < some.Count; n++) { bound[ls[0]] = n; foreach (var x in Statements(count.Body)) Do(x); } return;
				// Only where in the list it stands.
				case ILoopOperation loop when loop.Body.Descendants().OfType<IInvocationOperation>().Select(i => i.TargetMethod.Name).ToList() is { Count: > 0 } calls && calls.Contains("SortAfter") | calls.Contains("SortBefore") && calls.All(n => n is "SortAfter" or "SortBefore" or "HasIngredient" or "HasResult"): return;
				case IReturnOperation: return; default: Report.Miss(Where(m), "not translated yet: " + Short(s.Syntax)); return;
			}
		}
	}

	/// Names of groups that hold all food; what the group is called in the port.
	readonly HashSet<string> fed = new(), boxes = new(); readonly HashSet<string> written = new();
	/// Groups of all that put certain tiles down, with the item that stands for them.
	readonly Dictionary<string, (string Top, int[] Tiles)> placers = new(); string PlacerGroup(string g) { string name = Name + ":" + Snake(g[(g.IndexOf(':') + 1)..]); if (written.Add(name)) Add("recipes.toml", "group", new Table { ["name"] = name, ["items"] = new Plain("[" + Table.Text(placers[g].Top) + "]"), ["places"] = new Plain("[" + string.Join(", ", placers[g].Tiles) + "]") }); return name; }
	string OwnGroup(string g) { string name = Name + ":" + Snake(g[(g.IndexOf(':') + 1)..]); if (written.Add(name)) Add("recipes.toml", "group", new Table { ["name"] = name, ["items"] = new Plain("[" + string.Join(", ", groups[g].Select(Table.Text)) + "]") }); return name; }
	string ChestGroup(string g) { string name = Name + ":" + Snake(g[(g.IndexOf(':') + 1)..]); if (written.Add(name)) Add("recipes.toml", "group", new Table { ["name"] = name, ["chests"] = true }); return name; }
	string FoodGroup(string g) { string name = Name + ":" + Snake(g); if (written.Add(name)) Add("recipes.toml", "group", new Table { ["name"] = name, ["well_fed"] = true }); return name; }

	/// `dictionary.Add(Vanilla(259), ChangeIngredientStack(68, 2));` and so on: which recipes, and what is done to them.
	bool Changes(INamedTypeSymbol t, IMethodSymbol m)
	{
		var rows = Body(m)?.Descendants().OfType<IInvocationOperation>().Where(i => i.TargetMethod.Name == "Add" && i.Arguments.Length == 2 && i.Arguments[1].Parameter.Type.Name == "Action").ToList(); if (rows == null || rows.Count == 0) return false;
		foreach (var row in rows)
		{
			IOperation which = Bare(row.Arguments[0].Value), what = Bare(row.Arguments[1].Value); if (what is IDelegateCreationOperation made) what = Bare(made.Target);
			var results = which is IInvocationOperation { TargetMethod: var asks } w && Inner(asks)?.Syntax.ToString().Contains("HasResult") == true ? w.Arguments.SelectMany(a => ValuesOf(a.Value) ?? new() { Value(a.Value) }).Select(x => Vanilla("ItemID", x)).ToList() : null;
			var steps = new List<string>(); string lost = null; var others = new List<IOperation>(); var add = new List<ISymbol>();
			if (what is IMethodReferenceOperation { Method: var direct }) Go(Inner(direct), direct.Parameters[0]);
			else if (what is IInvocationOperation { TargetMethod: var maker } call && Inner(maker) is { } mb && mb.Descendants().OfType<IAnonymousFunctionOperation>().FirstOrDefault() is { } f)
			{
				foreach (var a in call.Arguments) { bound[maker.Parameters[a.Parameter.Ordinal]] = Value(a.Value); add.Add(maker.Parameters[a.Parameter.Ordinal]); if (Grouped(a.Value) is { } g) bound[maker.Parameters[a.Parameter.Ordinal]] = g; }
				Go(f.Body, f.Symbol.Parameters[0]);
			}
			else lost = "what is done to them";
			if (results == null || results.Count == 0 || results.Contains(null)) lost ??= "which recipes are meant";
			if (lost != null) { Report.Miss(Where(m), "a change of recipes is left out: " + Short(row.Syntax) + ": " + lost); add.ForEach(x => bound.Remove(x)); continue; }
			foreach (string result in results) if (steps.Contains("off")) Add("recipes.toml", "remove", new Table { ["result"] = result }); else if (steps.Count > 0) Add("recipes.toml", "change", new Table { ["result"] = result, ["steps"] = new Plain("[" + string.Join(", ", steps) + "]") });
			Report.Did("changed recipes"); if (others.Count > 0) Recipes(t, m, others); add.ForEach(x => bound.Remove(x));

			void Go(IOperation body, IParameterSymbol r)
			{
				var order = new Dictionary<long, long>(); var taken = new Dictionary<ISymbol, long>(SymbolEqualityComparer.Default); var olds = new Dictionary<ISymbol, string>(SymbolEqualityComparer.Default); bool Its(IOperation o) => Bare(o) is IParameterReferenceOperation p && SymbolEqualityComparer.Default.Equals(p.Parameter, r);
				void Lose(IOperation at) => lost ??= Short(at.Syntax);
				// `r.requiredItem[2]`, `r.requiredTile[n]`
				IOperation Place(IOperation o, string list) => Bare(o) is IPropertyReferenceOperation { Property.IsIndexer: true, Instance: { } inst } q && Bare(inst) is IMemberReferenceOperation { Instance: { } whose } mem && mem.Member.Name == list && Its(whose) ? q.Arguments[0].Value : null;
				void Ordered() { if (order.Count == 0) return; long n = order.Keys.Concat(order.Values).Max() + 1; steps.Add("[\"order\", " + string.Join(", ", Enumerable.Range(0, (int)n).Select(i => order.GetValueOrDefault(i, i))) + "]"); order.Clear(); taken.Clear(); }
				long? From(IOperation v) => Bare(v) is ILocalReferenceOperation l && taken.TryGetValue(l.Local, out long k) ? k : Place(v, "requiredItem") is { } i && Value(i) is { } n ? order.GetValueOrDefault(Convert.ToInt64(n), Convert.ToInt64(n)) : null;
				string StationOf(object v) => v is Named { Key: var own } ? own.StartsWith(Name + ":") && !Gone.Contains("tile:" + own[(Name.Length + 1)..]) ? own : null : v is long or int && Stations.TryGetValue(Convert.ToInt64(v), out string st) ? st == "AlchemyTable" ? "Bottle" : st : null;
				foreach (var s in body is IBlockOperation b ? Statements(b).ToList() : new List<IOperation> { body }) One(s); Ordered();
				void One(IOperation s)
				{
					switch (s)
					{
						case IReturnOperation { ReturnedValue: null }: return;
						case IVariableDeclarationGroupOperation d:
							foreach (var x in d.Declarations.SelectMany(y => y.Declarators))
							{
								var v = x.GetVariableInitializer()?.Value; if (v == null) { Lose(s); return; }
								if (Bare(v) is IInvocationOperation { TargetMethod.Name: "IndexOf", Instance: IMemberReferenceOperation { Member.Name: "requiredTile" } } at && StationOf(Value(at.Arguments[0].Value)) is { } old) olds[x.Symbol] = old;
								else if (From(v) is { } k) taken[x.Symbol] = k; else if (Value(v) is { } n) { bound[x.Symbol] = n; add.Add(x.Symbol); } else if (x.Symbol.Type.Name == "Recipe") { others.Add(s); } else Lose(s);
							}
							return;
						case IConditionalOperation { WhenFalse: null } c when c.Condition.Syntax.ToString() is var asked && (asked.Contains("requiredItem.Count") || asked.Contains("createItem.stack <") || c.Condition.Descendants().OfType<ILocalReferenceOperation>().Any(l => olds.ContainsKey(l.Local))): foreach (var x in Statements(c.WhenTrue)) One(x); return;
						case IExpressionStatementOperation { Operation: ISimpleAssignmentOperation w }:
							if (Place(w.Target, "requiredItem") is { } to && Value(to) is { } tn && From(w.Value) is { } from) { order[Convert.ToInt64(tn)] = from; return; }
							if (Place(w.Target, "requiredTile") is { } old2 && Bare(old2) is ILocalReferenceOperation ol && olds.TryGetValue(ol.Local, out string was) && StationOf(Value(w.Value)) is { } st1) { steps.Add($"[\"station\", \"{st1}\", \"{was}\"]"); return; }
							if (Bare(w.Target) is IMemberReferenceOperation { Member.Name: "stack", Instance: { } whose2 } && Value(w.Value) is { } many) { if (Place(whose2, "requiredItem") is { } pl && Value(pl) is { } pn) { Ordered(); steps.Add($"[\"count\", {pn}, {many}]"); return; } if (Bare(whose2) is IMemberReferenceOperation { Member.Name: "createItem", Instance: { } rr } && Its(rr)) { steps.Add($"[\"makes\", {many}]"); return; } }
							Lose(s); return;
						case IExpressionStatementOperation e when Bare(e.Operation) is IInvocationOperation i:
							{
								var args = i.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => a.Value).ToList(); if (i.Instance == null && args.Count > 0 && Its(args[0])) args.RemoveAt(0); else if (i.Instance == null || !Its(i.Instance)) { if (i.Syntax.ToString() is var other && !other.Contains(r.Name + ".")) { others.Add(s); return; } Lose(s); return; }
								object V(int n) => n < args.Count ? Value(args[n]) : null; string item = i.TargetMethod.TypeArguments.Length == 1 && Key(i.TargetMethod.TypeArguments[0]) is { } k ? k : Vanilla("ItemID", V(0)); object n1 = V(i.TargetMethod.TypeArguments.Length == 1 ? 0 : 1) ?? 1L; Ordered();
								switch (i.TargetMethod.Name)
								{
									case "DisableRecipe": steps.Add("off"); return;
									case "ChangeIngredientStack" when item != null: steps.Add($"[\"stack\", \"{item}\", {n1}]"); return;
									case "AddIngredient" when item != null: steps.Add($"[\"add\", \"{item}\", {n1}]"); return;
									case "RemoveIngredient" when item != null: steps.Add($"[\"remove\", \"{item}\"]"); return;
									case "AddCustomShimmerResult" when item != null: steps.Add($"[\"shimmer\", \"{item}\", {n1}]"); return;
									case "AddTile" when StationOf(i.TargetMethod.TypeArguments.Length == 1 && item != null ? new Named(item) : V(0)) is { } st2: steps.Add($"[\"station\", \"{st2}\"]"); return;
									case "AddRecipeGroup" when (V(0) as string ?? Grouped(args[0])) is { } g && OfVanilla(g) is { } known: steps.Add($"[\"add\", \"{known.Item}\", {V(1) ?? 1L}]"); steps.Add($"[\"group\", \"{known.Group}\"]"); return;
								}
								Lose(s); return;
							}
						default: Lose(s); return;
					}
				}
			}
		}
		return true;
	}
	string Grouped(IOperation o) { ReadGroups(); return Bare(o) is IMemberReferenceOperation m ? groupOf.GetValueOrDefault(m.Member) : null; }
	/// The group of vanilla's with the same things in it: no more can be put into a recipe that is there.
	static (string Item, string Group)? OfVanilla(string g) => g switch { "AnyGoldBar" => ("GoldBar", "GoldBar"), "AnyAdamantiteBar" => ("AdamantiteBar", "AdamantiteBar"), "AnyMythrilBar" => ("MythrilBar", "MythrilBar"), "AnyCobaltBar" => ("CobaltBar", "CobaltBar"), "AnySilverBar" => ("SilverBar", "SilverBar"), "IronBar" => ("IronBar", "IronBar"), "Wood" => ("Wood", "Wood"), "Sand" => ("SandBlock", "Sand"), _ => null };

	bool Shimmered(INamedTypeSymbol t, object to)
	{
		if (Vanilla("ItemID", to) is not { } name) return false; Report.Did("things Shimmer changes"); shimmers.Add(new Table { ["item"] = Name + ":" + Names[t], ["becomes"] = name }); return true;
	}
	/// Written when every item is.
	readonly List<Table> shimmers = new();
	/// `ItemID.Sets.ShimmerTransformToItem[3119] = 3118;` in a method of its own.
	void Shimmers(IMethodSymbol m)
	{
		inFile.Add(m); IOperation Which(IOperation o) => Bare(o) is IArrayElementReferenceOperation { Indices: { Length: 1 } n } c && FromLocal(c.ArrayReference) is var list && Bare(list) is IMemberReferenceOperation { Member: { Name: "ShimmerTransformToItem", ContainingType.ContainingType.Name: "ItemID" } } ? n[0] : null;
		foreach (var s in Statements(Body(m)).OfType<IExpressionStatementOperation>())
		{
			if (s.Operation is ISimpleAssignmentOperation w && Which(w.Target) is { } from)
			{
				var o = new Table(); if (Vanilla("ItemID", Value(from)) is { } item) o["item"] = item; else { Report.Miss(Where(m), "not translated yet: " + Short(s.Syntax)); continue; }
				if (Which(w.Value) is { } like && Vanilla("ItemID", Value(like)) is { } other) o["as"] = other; else if (Vanilla("ItemID", Value(w.Value)) is { } to) o["becomes"] = to; else { Report.Miss(Where(m), "not translated yet: " + Short(s.Syntax)); continue; }
				Add("recipes.toml", "shimmer", o); Report.Did("things Shimmer changes");
			}
			else if (Bare(s.Operation) is IInvocationOperation { TargetMethod: { IsStatic: true, DeclaringSyntaxReferences.Length: 1 } h } call && h.DeclaringSyntaxReferences[0].GetSyntax().ToString().Contains("ShimmerTransformToItem")) { foreach (var a in call.Arguments) bound[h.Parameters[a.Parameter.Ordinal]] = Value(a.Value); Shimmers(h); foreach (var p in h.Parameters) bound.Remove(p); }
		}
	}

	/// Settings and keys that nothing taken over asks for would change nothing in the game: they are left out.
	public void OnlyUsed(string code)
	{
		OnlyAnswered(code); if (!files.TryGetValue("settings.toml", out var all)) return; var parts = Regex.Split(all.ToString(), @"(?=^\[\[)", RegexOptions.Multiline).Where(p => p.Trim() != "").ToList(); var kept = parts.Where(p => Regex.Match(p, "^name = (\".*\")", RegexOptions.Multiline) is { Success: true } m && ((code ?? "").Contains((p.StartsWith("[[key]]") ? "Key(" : Regex.IsMatch(p, "^of = ", RegexOptions.Multiline) ? "listed(" : "set_to(") + m.Groups[1].Value) || (code ?? "").Contains("change_setting(" + m.Groups[1].Value))).ToList();
		foreach (var (head, what, one) in new[] { ("[[setting]]", "settings", "setting"), ("[[key]]", "keys", "key") }) { int n = kept.Count(p => p.StartsWith(head)), gone = parts.Count(p => p.StartsWith(head)) - n; if (gone > 0) Report.Miss("the " + what, $"{gone} belong to what is not taken over"); if (n > 0) Report.Done[what] = n; else Report.Done.Remove(what); }
		files.Remove("settings.toml"); if (kept.Count > 0) files["settings.toml"] = new StringBuilder(string.Concat(kept));
	}
	public void WriteFiles(string source, string code)
	{
		var info = new Table { ["name"] = Name, ["version"] = Mod.Version, ["title"] = Mod.Info.GetValueOrDefault("displayName") ?? Mod.Name, ["author"] = Mod.Info.GetValueOrDefault("author") ?? "", ["description"] = Media.Plain(Mod.Info.GetValueOrDefault("description")) is { Length: > 0 } about ? about : "Translated from tModLoader's " + Mod.Name + "." };
		if (Mod.Lists.TryGetValue("modReferences", out var need)) foreach (string n in need.Select(n => n.Split('@')[0]).Where(n => program == null || !InKit.Contains(n))) if (Others.GetValueOrDefault(n) is { There.Count: > 0 }) Report.Note("the mod", "of the mod " + n + ", which it needs, it can name the things; what calls its code is left out"); else Report.Miss("the mod", "it needs the mod " + n + ", of which nothing is translated; what it does with it is left out");
		// Only those of which it names something: the game does not load it without them.
		var named = Others.Values.Where(o => files.Values.Any(f => f.ToString().Contains("\"" + o.Short + ":")) || code?.Contains("\"" + o.Short + ":") == true).Select(o => Table.Text(o.Short)).ToList(); if (named.Count > 0) info["needs"] = new Plain("[" + string.Join(", ", named) + "]");
		// The game reads the first line: of what mod it is, and whether a newer translator would do more. `made` counts up when mods should be translated again.
		string made = File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "..", "made")).Trim(); File.WriteAllText(Path.Combine(to, "mod.toml"), $"# Translated from tModLoader's {Mod.Name} by the mod translator, {made}\n" + info.Write("x")[6..]);
		foreach (var f in files) File.WriteAllText(Path.Combine(to, f.Key), "# Written by the mod translator from " + source + ".\n" + f.Value.ToString().TrimEnd() + "\n");
	}
}
