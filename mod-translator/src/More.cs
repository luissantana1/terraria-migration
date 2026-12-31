// What mods made of code only are written with: texts, lists, sets, lambdas, classes of their own, tiles, items, keys, packets and settings. The other half of Code.cs;
// `rt/src/more.rs` is what it writes for.
using System; using System.Collections.Generic; using System.Globalization; using System.Linq; using System.Text; using System.Text.RegularExpressions;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	// ---- Types

	static readonly HashSet<string> Single = new() { "Mod", "ModSystem", "ModConfig", "ModCommand", "GlobalTile", "GlobalItem", "GlobalBuff", "GlobalWall", "GlobalNPC", "GlobalProjectile", "ModBiome", "ModMount", "ModPrefix", "Random", "UnifiedRandom" };
	/// A class of which each NPC or projectile has its own copy.
	static bool PerEntity(ITypeSymbol t) => Kind(t) is "GlobalNPC" or "GlobalProjectile" && t is INamedTypeSymbol n && Own(n, "get_InstancePerEntity") != null;
	static bool Copied(string rust) => !Regex.IsMatch(rust, @"\b(List|Grid|Points|House|Held|Step|When|Shape|Search|Weighted|Queue|Set|Dict|Str|Packet|Reader|Build|Call|O_\w+)\b");
	static readonly Dictionary<string, string> Known = new() { ["Terraria.Mount"] = "Player", ["Terraria.DataStructures.NPCAimedTarget"] = "Player", ["Microsoft.Xna.Framework.Point"] = "Pt", ["Terraria.DataStructures.Point16"] = "Pt", ["Microsoft.Xna.Framework.Color"] = "Rgb", ["Microsoft.Xna.Framework.Rectangle"] = "Rect", ["Microsoft.Xna.Framework.Vector3"] = "V3", ["Microsoft.Xna.Framework.Vector4"] = "V4", ["Terraria.ID.SetFactory"] = "The", ["Terraria.ID.SetFactory.NamedSetKey"] = "The", ["Terraria.ModLoader.StatModifier"] = "f32", ["Terraria.Player.DefenseStat"] = "i32", ["Terraria.Entity"] = "Body", ["Terraria.DataStructures.PlayerDeathReason"] = "The", ["Terraria.NPC.HitModifiers"] = "Change", ["Terraria.Player.HurtModifiers"] = "Change", ["Terraria.ModLoader.MultipliableFloat"] = "f32", ["Terraria.ModLoader.AddableFloat"] = "f32", ["Terraria.Audio.SoundStyle"] = "Noise", ["Terraria.Tile"] = "Tile", ["Terraria.Item"] = "Item", ["Terraria.ModLoader.ModKeybind"] = "Key", ["Terraria.ModLoader.ModPacket"] = "Packet", ["System.IO.BinaryReader"] = "Reader", ["Terraria.ModLoader.CommandCaller"] = "Player", ["Terraria.GameInput.TriggersSet"] = "The", ["Microsoft.Xna.Framework.GameTime"] = "The", ["Terraria.WorldBuilding.GenerationProgress"] = "The", ["Terraria.IO.GameConfiguration"] = "The" };
	string MoreType(ITypeSymbol t, IOperation at)
	{
		if (t.SpecialType == SpecialType.System_String) return "Str"; if (t.SpecialType == SpecialType.System_Char) return "char";
		if (t is IArrayTypeSymbol { Rank: 2 } two && !IsHouse(t)) return "Grid<" + Type(two.ElementType, at) + ">"; if (t is IArrayTypeSymbol { Rank: 1 } a) return a.ElementType.SpecialType == SpecialType.System_Object ? "List<Str>" : "List<" + Type(a.ElementType, at) + ">";
		if (Known.TryGetValue(t.ToDisplayString(), out string known)) return known; if (WorldType(t, at) is { } world) return world; if (ThingType(t, at) is { } thing1) return thing1; if ((t.Name == "ActiveEntityIterator" || t.ContainingType?.Name == "ActiveEntityIterator") && Iterates(t) is { } walk) return t.Name == "Enumerator" ? $"Walk<{Type(walk, at)}>" : $"Walk<{Type(walk, at)}>"; if (t.BaseType?.Name == "EntityDefinition") return "Definition";
		if (Kind(t) is { } k) { if (k is "ModPlayer" or "ModItem") return k == "ModItem" ? null : "Player"; if (k is "ModProjectile") return "Projectile"; if (k is "ModNPC") return "Npc"; if (PerEntity(t)) return k == "GlobalNPC" ? "Npc" : "Projectile"; if (Single.Contains(k)) return "The"; }
		if (t is INamedTypeSymbol { Name: "WeightedRandom", TypeArguments: { Length: 1 } drawn1 }) return $"Weighted<{Type(drawn1[0], at)}>"; if (DrawnType(t, at) is { } drawn) return drawn;
		if (t.ToDisplayString() is "System.Random" or "Terraria.Utilities.UnifiedRandom") return "The";
		if (t is INamedTypeSymbol { Name: "Span" or "ReadOnlySpan", TypeArguments: { Length: 1 } over } && t.ContainingNamespace.Name == "System") return $"List<{Type(over[0], at)}>";
		if (t is INamedTypeSymbol { IsGenericType: true } g && g.ContainingNamespace.ToDisplayString() is "System.Collections.Generic" or "System.Linq")
		{
			string[] of = g.TypeArguments.Select(x => Type(x, at)).ToArray();
			switch (g.Name) { case "List" or "IList" or "IEnumerable" or "ICollection" or "IReadOnlyList" or "IReadOnlyCollection" or "IOrderedEnumerable": return $"List<{of[0]}>"; case "Queue" or "Stack": return $"Queue<{of[0]}>"; case "HashSet" or "ISet": return $"Set<{of[0]}>"; case "Dictionary" or "IDictionary": return $"Dict<{of[0]}, {of[1]}>"; case "KeyValuePair": return $"({of[0]}, {of[1]})"; }
		}
		return t is INamedTypeSymbol own ? OwnType(own) : null;
	}
	static string Head(string rust) => rust.Split('<')[0];

	// ---- The mod's own classes and structures

	readonly Dictionary<INamedTypeSymbol, (string Name, string Text, string Error)> owned = new(SymbolEqualityComparer.Default);
	readonly HashSet<ISymbol> missing = new(SymbolEqualityComparer.Default);
	bool IsOwn(ITypeSymbol t) => Same1(t, AtTiles) || t?.Name == "ModTileEntity" && AtTile(t) || t is INamedTypeSymbol { DeclaringSyntaxReferences.Length: > 0, TypeKind: TypeKind.Class or TypeKind.Struct, IsStatic: false } && Kind(t) == null || t is INamedTypeSymbol { TypeKind: TypeKind.Interface, DeclaringSyntaxReferences.Length: > 0 } && Family(t) != null;
	string OwnType(INamedTypeSymbol t)
	{
		if (!IsOwn(t)) return null; var kin = Family(t); if (kin != null && !Same1(Oldest(t), t)) return OwnType(Oldest(t)); if (owned.TryGetValue(t, out var d)) return d.Error == null ? d.Name : throw new Unknown(null, "the class " + t.Name + ": " + d.Error);
		string n = "O_" + Snake(t.Name); while (owned.Values.Any(o => o.Name == n)) n += "2"; owned[t] = (n, "", null);
		try
		{
			if (t.IsGenericType) throw new Unknown(null, "it has types as arguments"); if (t.TypeKind == TypeKind.Class && !AtTile(t) && !Several(t) && t.BaseType?.SpecialType != SpecialType.System_Object && !MayBeKind(t.BaseType)) throw new Unknown(null, "it is a kind of " + t.BaseType?.ToDisplayString());
			// A variable of a kind that is not known (a picture, a function) does not cost the whole class: what asks for it is left out.
			var f = new List<(string N, string T)>(); string lost = null; if (kin != null) { f = Shared(kin); if (AtTile(t)) Common9(f); } else foreach (var m in Members(t)) try { f.Add((Id("f_" + m.Name), Type(TypeOf(m), null))); } catch (Unknown e) { lost = e.Message; missing.Add(m); Report.Note(Where(m), "this variable of the class is left out: " + e.Message); }
			if (f.Count == 0 && lost != null) throw new Unknown(null, lost); var b = new StringBuilder();
			if (t.TypeKind == TypeKind.Struct) b.Append($"#[derive(Clone, Default, PartialEq)]\npub struct {n} {{ {string.Concat(f.Select(x => $"pub {x.N}: {x.T}, "))}}}\nimpl Hashed for {n} {{ fn print(&self) -> u64 {{ {(f.Count == 0 ? "0" : string.Join(" ^ ", f.Select((x, i) => $"self.{x.N}.print().wrapping_mul({i * 2 + 31})")))} }} }}\n");
			else
			{
				b.Append($"#[derive(Default)]\npub struct {n}_in {{ class_: std::cell::Cell<i32>, {(HasOf(t) ? "of_: std::cell::Cell<i32>, " : "")}{string.Concat(f.Select(x => $"{x.N}: std::cell::RefCell<{x.T}>, "))}}}\n#[derive(Clone, Default)]\npub struct {n}(Option<std::rc::Rc<{n}_in>>);\nimpl {n} {{\nfn made() -> {n} {{ {n}(Some(Default::default())) }}\n"); if (kin != null) b.Append($"fn made_as(class: i32) -> {n} {{ let v = {n}::made(); v.0.as_ref().unwrap().class_.set(class); v }}\nfn class(&self) -> i32 {{ self.0.as_ref().map_or(0, |a| a.class_.get()) }}\n");
				if (HasOf(t)) b.Append("fn of_is(&self, of: i32) { self.0.as_ref().unwrap().of_.set(of) }\nfn of(&self) -> i32 { self.0.as_ref().map_or(0, |a| a.of_.get()) }\n");
				foreach (var x in f) b.Append($"fn {x.N}(&self) -> {x.T} {{ self.0.as_ref().expect(\"a {t.Name} that is null\").{x.N}.borrow().clone() }}\nfn put_{x.N}(&self, v: {x.T}) {{ *self.0.as_ref().expect(\"a {t.Name} that is null\").{x.N}.borrow_mut() = v }}\n");
				b.Append($"fn who(&self) -> usize {{ self.0.as_ref().map_or(0, |a| std::rc::Rc::as_ptr(a) as *const () as usize) }}\n}}\nimpl PartialEq for {n} {{ fn eq(&self, b: &{n}) -> bool {{ self.who() == b.who() }} }}\nimpl Hashed for {n} {{ fn print(&self) -> u64 {{ self.who() as u64 }} }}\nimpl Nul for {n} {{ fn null() -> {n} {{ {n}(None) }} fn is_null(&self) -> bool {{ self.0.is_none() }} }}\n");
			}
			owned[t] = (n, b.ToString(), null); return n;
		}
		catch (Unknown e) { owned[t] = (n, "", e.Message); throw new Unknown(null, "the class " + t.Name + ": " + e.Message); }
	}
	/// Of those it builds on first.
	IEnumerable<ISymbol> All1(INamedTypeSymbol t) => Family(t) != null && t.BaseType is { DeclaringSyntaxReferences.Length: > 0 } b ? All1(b).Concat(Members(t)) : Members(t);
	/// Its variables, those behind `{ get; set; }` too.
	static IEnumerable<ISymbol> Members(INamedTypeSymbol t) => t.GetMembers().Where(m => !m.IsStatic && (m is IFieldSymbol { IsImplicitlyDeclared: false, IsConst: false } || m is IPropertySymbol p && Auto(p)));
	static bool Auto(IPropertySymbol p) => p.DeclaringSyntaxReferences.Length > 0 && !p.IsAbstract && !p.IsIndexer && p.DeclaringSyntaxReferences[0].GetSyntax() is PropertyDeclarationSyntax { ExpressionBody: null, AccessorList: { } l } && l.Accessors.All(a => a.Body == null && a.ExpressionBody == null);
	static ITypeSymbol TypeOf(ISymbol m) => m is IFieldSymbol f ? f.Type : m is IEventSymbol v ? v.Type : ((IPropertySymbol)m).Type;
	/// What stands behind a variable's `=`, or null.
	IOperation First(ISymbol m) => (m.DeclaringSyntaxReferences[0].GetSyntax() switch { VariableDeclaratorSyntax v => v.Initializer?.Value, PropertyDeclarationSyntax p => p.Initializer?.Value, _ => null }) is { } e ? Model(e.SyntaxTree).GetOperation(Inner(e)) : null;
	/// Parentheses have no operation of their own.
	static ExpressionSyntax Inner(ExpressionSyntax e) => e is ParenthesizedExpressionSyntax p ? Inner(p.Expression) : e;

	/// `new C(...)`.
	string Created(IObjectCreationOperation n)
	{
		if (WorldMade(n) is { } world) return world; string t = Type(n.Type, n); var a = n.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToArray(); string A(int i) => E(a[i]); string made;
		if (IsOwn(n.Type))
		{
			if (Family(n.Type) != null) made = Begun(n.Constructor, a.Select(E).ToArray(), n, (INamedTypeSymbol)n.Type); else if (n.Constructor.DeclaringSyntaxReferences.Length > 0 && !n.Constructor.IsImplicitlyDeclared) made = Own(n.Constructor, null, a.Select(E).ToArray(), n); else made = Blank((INamedTypeSymbol)n.Type, t);
		}
		else switch (Head(t))
		{
			case "Noise": return NoiseOf(n) ?? throw new Unknown(n, "this sound");
			case "The": return "The"; case "Build": made = "Build::new()"; break; case "Rect" when a.Length == 4: made = $"Rect({A(0)}, {A(1)}, {A(2)}, {A(3)})"; break; case "V3" when a.Length == 3: made = $"V3({A(0)}, {A(1)}, {A(2)})"; break; case "V4" when a.Length == 1: made = $"{{ let v_ = {A(0)}; V4(v_, v_, v_, v_) }}"; break; case "V4" when a.Length == 4: made = $"V4({A(0)}, {A(1)}, {A(2)}, {A(3)})"; break; case "Pt": made = a.Length == 2 ? $"Pt({A(0)} as i32, {A(1)} as i32)" : a.Length == 0 ? "Pt(0, 0)" : throw new Unknown(n, "this point"); break;
			case "Rgb": made = a.Length == 0 ? "Rgb(0, 0, 0, 0)" : a.Length is 3 or 4 ? (Float(a[0].Type) ? $"Rgb::part({A(0)}, {A(1)}, {A(2)}, {(a.Length == 4 ? A(3) : "1.0")})" : $"Rgb::of({A(0)} as i32, {A(1)} as i32, {A(2)} as i32, {(a.Length == 4 ? A(3) + " as i32" : "255")})") : throw new Unknown(n, "this color"); break;
			case "Definition" when a.Length == 1 && a[0].Type.SpecialType == SpecialType.System_Int32: made = $"Definition(Some({A(0)}))"; break;
			case "List" or "Queue" or "Set" or "Dict":
			{
				string head = Head(t), of = $"<{t[(head.Length + 1)..]}"; if (n.Type.Name == "Stack" && a.Length > 0 && a[0].Type.SpecialType != SpecialType.System_Int32) throw new Unknown(n, "a stack made of something");
				if (n.Initializer is { } all && a.Length == 0)
				{
					var each = all.Initializers.Select(x => x switch { IInvocationOperation { TargetMethod.Name: "Add" } c => c.Arguments.Length == 1 ? E(c.Arguments[0].Value) : $"({E(c.Arguments[0].Value)}, {E(c.Arguments[1].Value)})", ISimpleAssignmentOperation { Target: IPropertyReferenceOperation { Arguments: { Length: 1 } k } } s => $"({E(k[0].Value)}, {E(s.Value)})", _ => throw new Unknown(x, "this in a list") });
					return $"{head}::{of}::of(vec![{string.Join(", ", each)}])";
				}
				if (a.Length > 0 && a[0].Type.SpecialType != SpecialType.System_Int32) made = $"{head}::{of}::of(({A(0)}).all())"; else made = $"{head}::{of}::new()"; break;
			}
			default: throw new Unknown(n, "a new " + n.Type.Name);
		}
		if (n.Initializer == null) return made; string pre = $"{{ let mut new_ = {made}; ";
		foreach (var x in n.Initializer.Initializers.Where(x => !(x is ISimpleAssignmentOperation { Target: IMemberReferenceOperation { Member: var lost } } && missing.Contains(lost))))
			if (x is ISimpleAssignmentOperation { Target: IMemberReferenceOperation { Instance: IInstanceReferenceOperation { ReferenceKind: InstanceReferenceKind.ImplicitReceiver } } m } s && IsOwn(n.Type)) pre += n.Type.IsValueType ? $"new_.{PlaceOf(m.Member)} = {E(s.Value)}; " : $"new_.put_{PlaceOf(m.Member)}({E(s.Value)}); "; else if (x is IMemberInitializerOperation { InitializedMember: IMemberReferenceOperation im } mi && IsOwn(n.Type) && mi.Initializer.Initializers.All(y => y is ISimpleAssignmentOperation { Target: IMemberReferenceOperation }))
			{
				// `At = { X = 7 }`: a part of what is there already.
				string fm = PlaceOf(im.Member); pre += $"let mut in_ = {(n.Type.IsValueType ? $"new_.{fm}.clone()" : $"new_.{fm}()")}; "; bool cls = IsOwn(im.Type) && !im.Type.IsValueType;
				foreach (ISimpleAssignmentOperation y in mi.Initializer.Initializers) { var pm = ((IMemberReferenceOperation)y.Target).Member; string part = pm.Name, v = E(y.Value); pre += IsOwn(im.Type) ? cls ? $"in_.put_{PlaceOf(pm)}({v}); " : $"in_.{PlaceOf(pm)} = {v}; " : Type(im.Type, x) == "Pt" ? $"in_.{(part == "X" ? 0 : 1)} = {v}; " : throw new Unknown(x, "this in a new " + n.Type.Name); }
				if (!cls) pre += n.Type.IsValueType ? $"new_.{fm} = in_; " : $"new_.put_{fm}(in_); ";
			}
			else throw new Unknown(x, "this in a new " + n.Type.Name);
		return pre + "new_ }";
	}
	/// One with what stands behind the `=` of its variables.
	string Blank(INamedTypeSymbol t, string rust)
	{
		string made = t.IsValueType ? rust + "::default()" : Family(t) != null ? $"{rust}::made_as({Number1(t)})" : rust + "::made()"; var first = All1(t).Where(m => !missing.Contains(m)).Select(m => (m, First(m))).Where(m => m.Item2 != null).ToList(); if (first.Count == 0) return made;
		return $"{{ let mut new_ = {made}; {string.Concat(first.Select(m => t.IsValueType ? $"new_.{PlaceOf(m.m)} = {Fits(m.Item2, TypeOf(m.m))}; " : $"new_.put_{PlaceOf(m.m)}({Fits(m.Item2, TypeOf(m.m))}); "))}new_ }}";
	}
	/// What stands behind a `=` has no conversion of its own in the tree when it is asked for alone.
	string Fits(IOperation v, ITypeSymbol t)
	{
		if (v.ConstantValue is { HasValue: true, Value: null }) return Empty(t, v); string to = Type(t, v); if (v.ConstantValue.HasValue && t.SpecialType is not SpecialType.None and not SpecialType.System_String and not SpecialType.System_Boolean and not SpecialType.System_Char) return Literal(Convert.ChangeType(v.ConstantValue.Value, System.Type.GetType("System." + t.SpecialType.ToString()[7..]), CultureInfo.InvariantCulture), t, v);
		if (v is IAnonymousFunctionOperation && to.StartsWith("Call<")) return AsValue(v, to, v);
		string e = E(v), from = v.Type == null ? to : Type(v.Type, v); return from == to ? e : to.StartsWith("Option<") ? $"Some({e})" : Head(to) == "List" && Head(from) is "Set" or "Queue" or "Dict" ? $"List::of(({e}).all())" : $"({e} as {to})";
	}
	string Empty(ITypeSymbol t, IOperation at) => Type(t, at) is var r && r is "bool" or "i32" or "f32" ? throw new Unknown(at, "null") : $"<{r} as Nul>::null()";

	/// A constructor.
	string Constructor(IMethodSymbol m, string name)
	{
		if (Family(m.ContainingType) != null) return FamilyConstructor(m, name);
		var t = m.ContainingType; string rust = Type(t, null); string ps = string.Join(", ", m.Parameters.Select(p => p.RefKind == RefKind.None ? $"mut {Id(p.Name)}: {Type(p.Type, null)}" : throw new Unknown(null, "a place given to a constructor")));
		if (m.DeclaringSyntaxReferences[0].GetSyntax() is not ConstructorDeclarationSyntax d) return $"fn {name}({ps}) -> {rust} {{\n{Blank(t, rust)}\n}}\n"; if (t.BaseType?.Name != "GenPass" && d.Initializer is { } i && i.ThisOrBaseKeyword.ValueText != "this" && i.ArgumentList.Arguments.Count > 0) throw new Unknown(null, "it begins with another one");
		if (d.DescendantNodes().OfType<ReturnStatementSyntax>().Any()) throw new Unknown(null, "it ends in several places"); var b = Model(d.SyntaxTree).GetOperation(d) as IConstructorBodyOperation; var body = b?.BlockBody ?? b?.ExpressionBody;
		string blank = d.Initializer?.ThisOrBaseKeyword.ValueText == "this" && t.BaseType?.Name != "GenPass" ? b?.Initializer?.DescendantsAndSelf().OfType<IInvocationOperation>().FirstOrDefault() is { TargetMethod: { DeclaringSyntaxReferences.Length: > 0 } c1 } i1 ? Own(c1, null, i1.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => E(a.Value)).ToArray(), i1) : throw new Unknown(b, "it begins with another one") : Blank(t, rust);
		return $"fn {name}({ps}) -> {rust} {{\nlet mut me = {blank};\n{S(body)}me\n}}\n";
	}

	/// A variable of one of the mod's own classes: of a class it is asked for by its name, a structure is a value and goes back whole.
	Place OwnMember(IMemberReferenceOperation r)
	{
		if (r.Instance == null || !IsOwn(r.Member.ContainingType) || !(r.Member is IFieldSymbol || r.Member is IPropertySymbol p && Auto(p))) return null; string t = Type(r.Member.ContainingType, r), f = PlaceOf(r.Member); if (missing.Contains(r.Member)) throw new Unknown(r, "a variable that is left out"); bool copy = Copied(Type(r.Type, r));
		if (!r.Member.ContainingType.IsValueType) return new($"let e_ = {E(r.Instance)};", $"e_.{f}()", v => $"{{ let v_ = {Stays(v, r.Type)}; e_.put_{f}(v_); }}");
		var on = Reached(r.Instance); return new(on.Pre, $"({on.Get}).{f}{(copy ? "" : ".clone()")}", v => $"{{ let mut p_ = {on.Get}; p_.{f} = {v}; {on.Set("p_")} }}");
	}
	/// Something that can be a value only, too.
	Place Reached(IOperation o) { try { return P(o); } catch (Unknown) { return new("", E(o), v => throw new Unknown(o, "a change in something that is only a value")); } }

	// ---- Variables that are no plain numbers, and settings

	static readonly HashSet<string> Plainly = new() { "i8", "u8", "i16", "u16", "i32", "u32", "i64", "u64", "bool", "f32", "f64", "V2" };
	readonly Dictionary<ISymbol, string> settings = new(SymbolEqualityComparer.Default); readonly HashSet<string> stores = new(); readonly Dictionary<ISymbol, (HashSet<Made> Needs, string Error)> begins = new(SymbolEqualityComparer.Default);
	static bool OfConfig(ISymbol m) => Kind(m.ContainingType) == "ModConfig" && !m.IsStatic;
	/// Name, title and the rest in settings.toml; false: a setting cannot be that.
	bool Setting(ISymbol m, bool shared, string group)
	{
		if (m.GetAttributes().Any(a => a.AttributeClass.Name == "JsonIgnoreAttribute") || m.DeclaredAccessibility != Accessibility.Public || m is IPropertySymbol { SetMethod: null } || m is IFieldSymbol { IsReadOnly: true }) return false;
		AttributeData Given(string n) => m.GetAttributes().FirstOrDefault(a => a.AttributeClass.Name == n + "Attribute"); object Arg(string n, int i) => Given(n) is { } a && a.ConstructorArguments.Length > i && a.ConstructorArguments[i].Kind != TypedConstantKind.Array ? a.ConstructorArguments[i].Value : null;
		var type = TypeOf(m); var t = new Table(); string name = Snake(m.Name); while (settings.Values.Any(v => v.Contains($"\"{name}\""))) name += "2"; string mine = $"Mods.{Mod.Name}.Configs.{m.ContainingType.Name}.{m.Name}.";
		string Words(string own, string key, string end) => Arg(own, 0) as string ?? (Arg(key, 0) is string k && texts.TryGetValue(k.TrimStart('$'), out string v) ? v : texts.GetValueOrDefault(mine + end)); var begins = Begins(m); object first = Arg("DefaultValue", 0) ?? (begins is { ConstantValue: { HasValue: true, Value: { } c } } ? c : null);
		t["name"] = name; t["title"] = Words("Label", "LabelKey", "Label") is { Length: > 0 } l && !l.StartsWith("$") ? Media.Plain(l) : Regex.Replace(m.Name, "([a-z0-9])([A-Z])", "$1 $2"); if (Words("Tooltip", "TooltipKey", "Tooltip") is { Length: > 0 } tip && !tip.StartsWith("$")) t["tooltip"] = Media.Plain(tip); if (group is { Length: > 0 }) t["group"] = group;
		string rust; string read = $"set_to(\"{name}\")";
		if (ListOf(type) is { } of)
		{
			// Only one whose beginning is known here: its things by their names.
			if (Listed(begins, of) is not { } begin) return false; t["of"] = of.Of; t["default"] = new Plain("[" + string.Join(", ", begin.Select(Table.Text)) + "]"); if (shared) t["shared"] = true; Add("settings.toml", "setting", t); settings[m] = $"listed(\"{name}\")"; Report.Did("settings"); return true;
		}
		if (type.SpecialType == SpecialType.System_Boolean) { t["default"] = first is true; rust = $"({read} != 0.0)"; }
		else if (type.TypeKind == TypeKind.Enum)
		{
			var all = type.GetMembers().OfType<IFieldSymbol>().Where(f => f.HasConstantValue).ToList(); if (all.Count == 0) return false; string under = Type(type, null); int at = Math.Max(0, all.FindIndex(f => Convert.ToInt64(f.ConstantValue) == Convert.ToInt64(first ?? 0)));
			t["default"] = all[at].Name; t["choices"] = new Plain("[" + string.Join(", ", all.Select(f => Table.Text(f.Name))) + "]");
			// What the player reads for each.
			var named = all.Select(f => texts.GetValueOrDefault($"Mods.{Mod.Name}.Configs.{type.Name}.{f.Name}.Label") is { Length: > 0 } l2 && !l2.StartsWith("$") ? Media.Plain(l2) : Regex.Replace(f.Name, "([a-z0-9])([A-Z])", "$1 $2")).ToList(); if (!named.SequenceEqual(all.Select(f => f.Name))) t["titles"] = new Plain("[" + string.Join(", ", named.Select(Table.Text)) + "]"); rust = $"(match {read} as i32 {{ {string.Concat(all.Select((f, i) => $"{i} => {Literal(f.ConstantValue, type, null)}, "))}_ => 0 }})";
		}
		else if (type.SpecialType is >= SpecialType.System_SByte and <= SpecialType.System_Double and not SpecialType.System_Decimal)
		{
			bool part = Float(type); double D(object v, double none) => v == null ? none : Convert.ToDouble(v, CultureInfo.InvariantCulture); double min = D(Arg("Range", 0), 0), max = D(Arg("Range", 1), part ? 1 : 100), now = D(first, 0), step = D(Arg("Increment", 0), part ? 0.01 : 1); min = Math.Min(min, now); max = Math.Max(max, now); if (max <= min) max = min + 1; if (step <= 0) step = part ? 0.01 : 1;
			object N(double v) => part ? v : (long)v; t["default"] = N(now); t["min"] = N(min); t["max"] = N(max); t["step"] = N(step); string to = Type(type, null); rust = to == "f32" ? read : $"({read} as {to})";
		}
		else if (type.SpecialType == SpecialType.System_String && Given("OptionStrings") is { } o && o.ConstructorArguments.Length == 1)
		{
			var all = o.ConstructorArguments[0].Values.Select(v => v.Value as string).ToList(); t["default"] = all.Contains(first as string) ? first : all[0]; t["choices"] = new Plain("[" + string.Join(", ", all.Select(Table.Text)) + "]"); rust = $"(match {read} as i32 {{ {string.Concat(all.Select((f, i) => $"{i} => Str::of({Table.Text(f)}), "))}_ => Str::of(\"\") }})";
		}
		else return false;
		if (shared) t["shared"] = true; Add("settings.toml", "setting", t); settings[m] = rust; Report.Did("settings"); return true;
	}
	/// What it begins with: what the constructor gives it goes before what stands behind its `=`.
	IOperation Begins(ISymbol m)
	{
		foreach (var c in m.ContainingType.InstanceConstructors.Where(c => c.Parameters.Length == 0 && c.DeclaringSyntaxReferences.Length > 0))
			if (c.DeclaringSyntaxReferences[0].GetSyntax() is ConstructorDeclarationSyntax { Body: { } b }) foreach (var a in b.Statements.OfType<ExpressionStatementSyntax>().Select(s => s.Expression).OfType<AssignmentExpressionSyntax>().Reverse())
				if (Model(a.SyntaxTree).GetOperation(a) is ISimpleAssignmentOperation { Target: IMemberReferenceOperation r } to && SymbolEqualityComparer.Default.Equals(r.Member, m)) return to.Value;
		return First(m);
	}
	void Config(INamedTypeSymbol t)
	{
		bool shared = Own(t, "get_Mode") is { } m && m.DeclaringSyntaxReferences[0].GetSyntax().DescendantNodesAndSelf().Any(n => n.ToString().EndsWith("ServerSide"));
		// The words over a part of the page count until the next; with several pages a page's own name is over what stands before the first.
		string page = $"Mods.{Mod.Name}.Configs.{t.Name}.", group = things.Count(o => Kind(o) == "ModConfig") > 1 ? Media.Plain(texts.GetValueOrDefault(page + "DisplayName") is { Length: > 0 } d ? d : Regex.Replace(t.Name, "([a-z0-9])([A-Z])", "$1 $2")) : null;
		foreach (var s in Members(t))
		{
			if (s.GetAttributes().FirstOrDefault(a => a.AttributeClass.Name == "HeaderAttribute") is { ConstructorArguments: { Length: 1 } h } && h[0].Value is string head)
				group = Media.Plain(head.StartsWith("$") ? texts.GetValueOrDefault(head[1..]) ?? Regex.Replace(head[(head.LastIndexOf('.') + 1)..], "([a-z0-9])([A-Z])", "$1 $2") : texts.GetValueOrDefault(page + "Headers." + head) ?? (head.Contains(' ') ? head : Regex.Replace(head, "([a-z0-9])([A-Z])", "$1 $2")));
			if (!Setting(s, shared, group) && s.DeclaredAccessibility == Accessibility.Public) Report.Note(Where(s), "a " + TypeOf(s).ToDisplayString(SymbolDisplayFormat.MinimallyQualifiedFormat) + " cannot be set in the menu: it begins as the mod says it, each time");
		}
	}
	/// `List<TileDefinition>` and its like: what the port calls it, and where its names stand.
	static (string Of, string Ids)? ListOf(ITypeSymbol t) => t is INamedTypeSymbol { Name: "List", TypeArguments: { Length: 1 } a } ? a[0].Name switch { "ItemDefinition" => ("items", "ItemID"), "TileDefinition" => ("tiles", "TileID"), "NPCDefinition" => ("npcs", "NPCID"), "ProjectileDefinition" => ("projectiles", "ProjectileID"), "BuffDefinition" => ("buffs", "BuffID"), _ => null } : null;
	readonly Dictionary<string, Dictionary<long, string>> idNames = new();
	Dictionary<long, string> IdNames(string ids) => idNames.TryGetValue(ids, out var all) ? all : idNames[ids] = (C.GetTypeByMetadataName("Terraria.ID." + ids)?.GetMembers().OfType<IFieldSymbol>() ?? Array.Empty<IFieldSymbol>()).Where(f => f.HasConstantValue && f.Name is not ("Count" or "None") && f.Type.SpecialType is >= SpecialType.System_SByte and <= SpecialType.System_UInt64).GroupBy(f => Convert.ToInt64(f.ConstantValue)).ToDictionary(g => g.Key, g => g.First().Name);
	/// The names a list begins with; null: they are not written down.
	List<string> Listed(IOperation o, (string Of, string Ids) of)
	{
		var all = new List<string>(); if (o == null) return all; o = Bare(o); if (o is ILiteralOperation) return all; IEnumerable<IOperation> each;
		if (o is IObjectCreationOperation { Arguments.Length: 0 } n) each = n.Initializer?.Initializers.Select(i => i is IInvocationOperation { Arguments.Length: 1 } add ? add.Arguments[0].Value : i) ?? Array.Empty<IOperation>(); else if (o is ICollectionExpressionOperation c) each = c.Elements; else return null;
		foreach (var e in each)
		{
			if (Bare(e) is not IObjectCreationOperation { Arguments: { Length: 1 or 2 } a }) return null; var v = a.OrderBy(x => x.Parameter.Ordinal).Select(x => Value(x.Value)).ToArray(); string name = null;
			if (a.Length == 1 && v[0] is string key) { var p = key.Split(new[] { '/', ' ' }, 2); v = p.Length == 2 ? new object[] { p[0], p[1] } : new object[] { "Terraria", key }; }
			if (v.Length == 2) name = v[0] as string == "Terraria" ? v[1] as string : v[0] as string == Mod.Name && v[1] is string own ? Name + ":" + Snake(own) : null; else if (v[0] != null && v[0] is not string) IdNames(of.Ids).TryGetValue(Convert.ToInt64(v[0]), out name);
			// What another mod has cannot be here.
			if (name != null) { if (!all.Contains(name)) all.Add(name); } else if (v[0] == null) return null; else Report.Note("a setting", "of what it begins with, " + Short(e.Syntax) + " is left out");
		}
		return all;
	}
	/// `KeybindLoader.RegisterKeybind`: the variable it goes to stands for the key.
	readonly Dictionary<ISymbol, string> keys = new(SymbolEqualityComparer.Default);
	void Keys()
	{
		foreach (var tree in C.SyntaxTrees) foreach (var c in tree.GetRoot().DescendantNodes().OfType<InvocationExpressionSyntax>().Where(c => c.Expression.ToString().EndsWith("RegisterKeybind")))
			if (Model(tree).GetOperation(c) is IInvocationOperation { TargetMethod.ContainingType.Name: "KeybindLoader" } i)
			{
				var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToArray(); if (a[1].ConstantValue.Value is not string title) { Report.Miss("a key", "its name is not a fixed text"); continue; } object v = a[2].ConstantValue.Value;
				string k = v as string ?? a[2].Type.GetMembers().OfType<IFieldSymbol>().FirstOrDefault(f => f.HasConstantValue && Equals(f.ConstantValue, v))?.Name; if (k is null or "None") k = "OemPipe"; string n = Snake(title); if (keys.ContainsValue(n)) continue; var t = new Table { ["name"] = n };
				t["title"] = texts.GetValueOrDefault($"Mods.{Mod.Name}.Keybinds.{title}.DisplayName") ?? Regex.Replace(title, "([a-z0-9])([A-Z])", "$1 $2"); t["default"] = k; Add("settings.toml", "key", t); Report.Did("keys");
				for (IOperation p = i.Parent; p != null; p = p.Parent) if (p is ISimpleAssignmentOperation { Target: IMemberReferenceOperation r }) { keys[r.Member] = n; break; } else if (p is IFieldInitializerOperation f) { keys[f.InitializedFields[0]] = n; break; } else if (p is IPropertyInitializerOperation q) { keys[q.InitializedProperties[0]] = n; break; }
			}
	}

	// ---- Values

	string Null(IOperation o) => o is IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals } b && (Nothing(b.LeftOperand) ? b.RightOperand : Nothing(b.RightOperand) ? b.LeftOperand : null) is { } v ? $"{(b.OperatorKind == BinaryOperatorKind.Equals ? "" : "!")}({E(Unboxed(v))}).is_null()" : null;
	static bool Nothing(IOperation o) => Bare(o) is ILiteralOperation { ConstantValue: { HasValue: true, Value: null } };
	/// Without the conversion to `object` or an interface.
	static IOperation Unboxed(IOperation o) { while (o is IConversionOperation { OperatorMethod: null } c && (c.Type?.SpecialType == SpecialType.System_Object || c.Type?.TypeKind == TypeKind.Interface) || o is IParenthesizedOperation) o = o is IConversionOperation d ? d.Operand : ((IParenthesizedOperation)o).Operand; return o; }
	int accesses; readonly Stack<string> reached = new();

	/// Null: it is nothing of this kind.
	string MoreValue(IOperation o)
	{
		if (ThingValue(o) is { } thing) return thing; if (o is IBinaryOperation eq && Null(o) is { } isNull) return isNull; if (LandValue(o) is { } land) return land; if (DrawnValue(o) is { } drawn) return drawn;
		switch (o)
		{
			case IBinaryOperation { Type.SpecialType: SpecialType.System_String, OperatorKind: BinaryOperatorKind.Add } b: return "cat(&[" + string.Join(", ", Sum(b).Select(x => $"&({E(Unboxed(x))})")) + "])";
			case IInterpolatedStringOperation s: return "cat(&[" + string.Join(", ", s.Parts.Select(p => p switch { IInterpolatedStringTextOperation t => "&" + Table.Text(t.Text.ConstantValue.Value as string ?? "") + ".show()", IInterpolationOperation { Alignment: null } i => i.FormatString == null ? $"&({E(Unboxed(i.Expression))})" : "&" + Formed(E(Unboxed(i.Expression)), i.FormatString.ConstantValue.Value as string, i), _ => throw new Unknown(p, "this part of a text") })).Replace("\".show()", "\".to_string()") + "])";
			case IInstanceReferenceOperation { ReferenceKind: InstanceReferenceKind.ContainingTypeInstance }: return Kind(o.Type) != null && Type(o.Type, o) == "The" ? "The" : Copied(Type(o.Type, o)) ? "me" : "me.clone()";
			case IObjectCreationOperation n when n.Type.ToDisplayString() != "Microsoft.Xna.Framework.Vector2" && Maybe(o) == null: return Created(n);
			case IArrayCreationOperation g2 when g2.DimensionSizes.Length == 2 && !IsHouse(g2.Type): { string of = Type(((IArrayTypeSymbol)g2.Type).ElementType, o); return g2.Initializer is { } rows ? $"Grid::<{of}>::of({E(g2.DimensionSizes[0])}, {E(g2.DimensionSizes[1])}, vec![{string.Join(", ", rows.ElementValues.SelectMany(r => ((IArrayInitializerOperation)r).ElementValues).Select(E))}])" : $"Grid::<{of}>::sized({E(g2.DimensionSizes[0])}, {E(g2.DimensionSizes[1])})"; }
			case IArrayCreationOperation a when a.DimensionSizes.Length == 1: { string of = Type(((IArrayTypeSymbol)a.Type).ElementType, o); return a.Initializer is { } i ? $"List::<{of}>::of(vec![{string.Join(", ", i.ElementValues.Select(E))}])" : $"List::<{of}>::sized({E(a.DimensionSizes[0])}, Default::default())"; }
			case ICollectionExpressionOperation c: { string t = Type(c.Type, o), h = Head(t); return $"{h}::<{t[(h.Length + 1)..]}::of(vec![{string.Join(", ", c.Elements.Select(E))}])"; }
			case IDelegateCreationOperation d: return E(d.Target);
			case IAnonymousFunctionOperation f: { string left = leave; leave = null; var (was, before) = (new HashSet<ILocalSymbol>(dusts, SymbolEqualityComparer.Default), jumps.Count); string back = Type(f.Symbol.ReturnType, o), body = "{\n" + string.Concat(f.Body.Operations.Select(S)) + "}"; leave = left; if (back != "()" && f.Body.Operations.LastOrDefault() is not IReturnOperation) body = body[..^1] + "#[allow(unreachable_code)]\n{ unreachable!() }\n}"; return $"|{string.Join(", ", f.Symbol.Parameters.Select(p => $"mut {Id(p.Name)}: {Type(p.Type, o)}"))}|{(back == "()" ? "" : " -> " + back)} {body}"; }
			case IMethodReferenceOperation m when m.Method.DeclaringSyntaxReferences.Length > 0: { string[] ps = m.Method.Parameters.Select((p, i) => $"a{i}_").ToArray(); return $"|{string.Join(", ", ps.Zip(m.Method.Parameters, (n, p) => n + ": " + Type(p.Type, o)))}| {Own(m.Method, m.Instance, ps, o)}"; }
			case IConditionalAccessInstanceOperation when reached.Count > 0: return Copied(Type(o.Type, o)) ? reached.Peek() : reached.Peek() + ".clone()";
			case IConditionalAccessOperation a:
			{
				string n = "c" + ++accesses + "_", on = E(a.Operation); reached.Push(n); string then; try { then = E(a.WhenNotNull); } finally { reached.Pop(); }
				if (a.Operation.Type is INamedTypeSymbol { OriginalDefinition.SpecialType: SpecialType.System_Nullable_T }) throw new Unknown(o, "?. after a value that may be missing");
				if (a.Type.SpecialType == SpecialType.System_Void) return $"{{ let {n} = {on}; if !{n}.is_null() {{ {then}; }} }}"; bool maybe = Type(a.Type, o).StartsWith("Option<") && !Type(a.WhenNotNull.Type, o).StartsWith("Option<"); return $"{{ let {n} = {on}; if {n}.is_null() {{ {(maybe ? "None" : Empty(a.Type, o))} }} else {{ {(maybe ? $"Some({then})" : then)} }} }}";
			}
			case ICoalesceOperation c: { bool open = Type(c.Value.Type, o).StartsWith("Option<") && !Type(c.Type, o).StartsWith("Option<"); return open ? $"match {E(c.Value)} {{ Some(v_) => v_, None => {E(c.WhenNull)} }}" : $"{{ let v_ = {E(c.Value)}; if v_.is_null() {{ {E(c.WhenNull)} }} else {{ v_ }} }}"; }
			case IIsPatternOperation p: { string v = "is" + ++accesses + "_"; return $"{{ let {v} = {E(Unboxed(p.Value))}; {Fit(p.Pattern, v, p.Value.Type)} }}"; }
			case ISwitchExpressionOperation s:
			{
				string v = "is" + ++accesses + "_"; var b = new StringBuilder($"{{ let {v} = {E(s.Value)}; "); bool all = false;
				foreach (var a in s.Arms) { if (all) break; string test = a.Pattern is IDiscardPatternOperation ? "true" : Fit(a.Pattern, v, s.Value.Type); if (a.Guard != null) test = $"({test}) && {E(a.Guard)}"; all = test == "true"; b.Append(all ? $"{{ {E(a.Value)} }}" : $"if {test} {{ {E(a.Value)} }} else "); }
				return b.Append(all ? " }" : "{ panic!(\"nothing fits\") } }").ToString();
			}
			case IArrayElementReferenceOperation { Indices.Length: 1 } a when a.ArrayReference is IFieldReferenceOperation { Field: { Name: "inventory" or "armor", ContainingType.Name: "Player" } } i: return $"Item::of({E(i.Instance)}, {(i.Field.Name == "armor" ? "60 + " : "")}{E(a.Indices[0])})";
			case IArrayElementReferenceOperation { ArrayReference: IFieldReferenceOperation { Field: { ContainingType.Name: "Main", Name: "item" } } } a: return $"Item({E(a.Indices[0])})";
			case IArrayElementReferenceOperation { ArrayReference: IFieldReferenceOperation { Field.IsStatic: true } l } a when l.Field.DeclaringSyntaxReferences.Length == 0 && l.Type is IArrayTypeSymbol { ElementType.SpecialType: SpecialType.System_Boolean } && ListName(l.Field) is { } list: return $"is_so(\"{list}\", {E(a.Indices[0])} as i32)";
			case IArrayElementReferenceOperation { Indices.Length: 1 } a when Bank(a.ArrayReference) is { } b: return $"in_bank({E(b.Of)}, {b.Which}, {E(a.Indices[0])})";
			case IFieldReferenceOperation i when Bank(i) is { } b: return $"banked({E(b.Of)}, {b.Which})";
			case IFieldReferenceOperation { Field: { Name: "inventory" or "armor", ContainingType.Name: "Player" } } i: return $"{(i.Field.Name == "armor" ? "worn" : "carried")}({E(i.Instance)})";
			case IMemberReferenceOperation r: return Member(r);
		}
		return null;
	}
	/// `player.bank.item` to `bank4`: whose, and which of the four.
	static (IOperation Of, int Which)? Bank(IOperation o) => o is IFieldReferenceOperation { Field: { Name: "item", ContainingType.Name: "Chest" }, Instance: IFieldReferenceOperation { Field: { Name: "bank" or "bank2" or "bank3" or "bank4", ContainingType.Name: "Player" } } b } ? (b.Instance, b.Field.Name == "bank" ? 0 : b.Field.Name[4] - '1') : null;
	static string ListName(IFieldSymbol f) => f.ContainingType.Name == "Main" ? "Main." + f.Name : f.ContainingType is { Name: "Conversion", ContainingType: { Name: "Sets", ContainingType.Name: "TileID" } } ? "TileID.Sets.Conversion." + f.Name : f.ContainingType.Name == "Sets" && f.ContainingType.ContainingType?.Name is "TileID" or "WallID" or "ItemID" or "NPCID" or "ProjectileID" or "BuffID" ? f.ContainingType.ContainingType.Name + ".Sets." + f.Name : null;
	static IEnumerable<IOperation> Sum(IOperation o) => o is IBinaryOperation { Type.SpecialType: SpecialType.System_String, OperatorKind: BinaryOperatorKind.Add, ConstantValue.HasValue: false } b ? Sum(b.LeftOperand).Concat(Sum(b.RightOperand)) : new[] { o };
	string FormedBy(string v, IOperation f) => Bare(f) is IInterpolatedStringOperation { Parts: { Length: 2 } p } && p[0] is IInterpolatedStringTextOperation { Text.ConstantValue.Value: string how } && (how is "N" or "F") && p[1] is IInterpolationOperation n ? $"{(how == "N" ? "grouped" : "places")}({v} as f64, ({E(n.Expression)}).max(0) as usize)" : null;
	string Formed(string v, string f, IOperation at)
	{
		if (Regex.Match(f ?? "", @"^#$") is { Success: true }) return $"{{ let v_ = places({v} as f64, 0); if v_.or_empty() == \"0\" {{ Str::of(\"\") }} else {{ v_ }} }}"; if (Regex.Match(f ?? "", @"^F(\d*)$") is { Success: true } m) return $"places({v} as f64, {(m.Groups[1].Value == "" ? "2" : m.Groups[1].Value)})"; if (Regex.Match(f ?? "", @"^0(?:\.(0+))?$") is { Success: true } z) return $"places({v} as f64, {z.Groups[1].Length})"; if (Regex.Match(f ?? "", @"^[nN](\d*)$") is { Success: true } g) return $"grouped({v} as f64, {(g.Groups[1].Value == "" ? "2" : g.Groups[1].Value)})"; if (Regex.Match(f ?? "", @"^(?:D(\d+)|(0{2,}))$") is { Success: true } d) return $"Str::of(&format!(\"{{:0{(d.Groups[1].Success ? d.Groups[1].Value : d.Groups[2].Length.ToString())}}}\", {v}))"; throw new Unknown(at, "a number written so: " + f);
	}
	/// Whether the value called `v` fits a pattern.
	string Fit(IPatternOperation p, string v, ITypeSymbol t)
	{
		string val = t != null && Copied(Type(t, p)) ? v : v + ".clone()";
		switch (p)
		{
			case IConstantPatternOperation { Value: var c }: return Bare(c).ConstantValue is { HasValue: true, Value: null } ? v + ".is_null()" : $"({val} == {(t != null && Type(t, p).StartsWith("Option<") ? $"Some({E(c)})" : E(c))})";
			case INegatedPatternOperation n: return $"!({Fit(n.Pattern, v, t)})"; case IBinaryPatternOperation b: return $"(({Fit(b.LeftPattern, v, t)}) {(b.OperatorKind == BinaryOperatorKind.Or ? "||" : "&&")} ({Fit(b.RightPattern, v, t)}))";
			case IRelationalPatternOperation r: return $"({val} {(r.OperatorKind switch { BinaryOperatorKind.LessThan => "<", BinaryOperatorKind.LessThanOrEqual => "<=", BinaryOperatorKind.GreaterThan => ">", _ => ">=" })} {E(r.Value)})"; case IDiscardPatternOperation: return "true";
			case IDeclarationPatternOperation { MatchedType: { } sub } of when !Same1(sub, t) && Related(sub, t): return $"({IsIt(v, sub)} && {{ {(of.DeclaredSymbol is ILocalSymbol sl ? Id(sl.Name) + " = " + val + "; " : "")}true }})"; case ITypePatternOperation { MatchedType: { } sub2 } when Related(sub2, t): return IsIt(v, sub2);
			case IDeclarationPatternOperation { DeclaredSymbol: ILocalSymbol l, MatchesNull: false } d when SymbolEqualityComparer.Default.Equals(d.MatchedType, t): return $"{{ {Id(l.Name)} = {val}; !{v}.is_null() }}";
		}
		// `Main.projectile[i].ModProjectile is Bolt b`: which kind it is says it. `P { Fake: false }`: its variables one by one.
		if (p is IDeclarationPatternOperation { MatchedType: INamedTypeSymbol kind } its && kind.DeclaringSyntaxReferences.Length > 0 && Kind(kind) is "ModProjectile" or "ModNPC" && Kind(kind) == (Kind(t) ?? t?.Name) && !((INamedTypeSymbol)its.MatchedType).IsAbstract)
			return $"({v}.whole({(Kind(kind) == "ModNPC" ? "npc" : "projectile")}::KIND) == {Number(Kind(kind) == "ModNPC" ? "NPC" : "PROJECTILE", Key(kind))} && {{ {(its.DeclaredSymbol is ILocalSymbol to ? Id(to.Name) + " = " + Young(kind, v) + "; " : "")}true }})";
		if (p is IRecursivePatternOperation { MatchedType: INamedTypeSymbol kind2, DeconstructionSubpatterns.Length: 0 } with && kind2.DeclaringSyntaxReferences.Length > 0 && Kind(kind2) is "ModProjectile" or "ModNPC" && Kind(kind2) == (Kind(t) ?? t?.Name) && !((INamedTypeSymbol)with.MatchedType).IsAbstract)
		{
			var b = new System.Text.StringBuilder($"({v}.whole({(Kind(kind2) == "ModNPC" ? "npc" : "projectile")}::KIND) == {Number(Kind(kind2) == "ModNPC" ? "NPC" : "PROJECTILE", Key(kind2))}"); var before = matched; matched = v;
			try { foreach (var s in with.PropertySubpatterns) b.Append(" && " + Fit(s.Pattern, E(s.Member), s.Member.Type)); } finally { matched = before; }
			return b.Append(with.DeclaredSymbol is ILocalSymbol to2 ? $" && {{ {Id(to2.Name)} = {v}; true }})" : ")").ToString();
		}
		// `Desk { Lit: false } d`, `{ Length: 3 }`: it is there, of that kind, and its values one by one.
		if (p is IRecursivePatternOperation { DeconstructionSubpatterns.Length: 0, MatchedType: { } kind3 } like && t is { IsReferenceType: true } && (Same1(kind3, t) || Related(kind3, t)))
		{
			var b = new System.Text.StringBuilder(Same1(kind3, t) ? $"(!{v}.is_null()" : $"({IsIt(v, kind3)}"); var before = matched; matched = val;
			try { foreach (var s in like.PropertySubpatterns) b.Append(" && " + Fit(s.Pattern, E(s.Member), s.Member.Type)); } finally { matched = before; }
			return b.Append(like.DeclaredSymbol is ILocalSymbol to3 ? $" && {{ {Id(to3.Name)} = {val}; true }})" : ")").ToString();
		}
		throw new Unknown(p, "this pattern");
	}

	string Me() => "Player(tmod_rt::me())";
	/// Values of tiles, items and the rest that are only read; what can be written too is in `MorePlace`.
	string Member(IMemberReferenceOperation r)
	{
		if (WorldKnown(Full(r.Member), r.Member) is { } gen) return gen; if (WorldPlace(r) is { } wp) return wp.Pre == "" ? wp.Get : $"{{ {wp.Pre} {wp.Get} }}"; if (ItemHere(r) is { } here) return here; if (Sides(r) is { } side) return side; var m = r.Member; string full = Full(m), n = m.Name, of = m.ContainingType.Name; if (keys.TryGetValue(m, out string key)) return $"Key(\"{key}\")"; if (settings.TryGetValue(m, out string set)) return set;
		// `Instance`, and whatever else holds the one there is.
		if (m.DeclaringSyntaxReferences.Length > 0 && Kind(TypeOf(m)) != null && MoreType(TypeOf(m), r) == "The") return "The"; if (m is IPropertySymbol { Name: "Mod" } && of is "ModType" or "ModConfig" or "ModCommand") return "The"; if (n == "Mod" && Kind(m.ContainingType) != null) return "The";
		switch (full)
		{
			case "Terraria.Main.mouseRight": return $"{Me()}.is(player::MOUSE_RIGHT)"; case "Terraria.Main.mouseRightRelease": return $"{Me()}.is(player::MOUSE_RIGHT_FRESH)"; case "Terraria.Main.mouseLeft": return $"{Me()}.is(player::MOUSE_LEFT)"; case "Terraria.Main.mouseLeftRelease": return $"{Me()}.is(player::MOUSE_LEFT_FRESH)";
			case "Terraria.Player.tileRangeX": return $"{Me()}.whole(player::LAST_TILE_RANGE_X)"; case "Terraria.Player.tileRangeY": return $"{Me()}.whole(player::LAST_TILE_RANGE_Y)"; case "Terraria.Player.manaSickTime": return "300";
			case "Terraria.Player.tileTargetX": return $"{Me()}.whole(player::TILE_X)"; case "Terraria.Player.tileTargetY": return $"{Me()}.whole(player::TILE_Y)"; case "Terraria.Main.gameMenu" or "Terraria.Main.gamePaused": return "false"; case "Terraria.Main.GameUpdateCount": return "(of_world(world::TICKS) as u32)"; case "Terraria.WorldGen.crimson": return "(of_world(world::CRIMSON) != 0.0)";
			case "Terraria.Main.screenPosition": return "V2(of_world(world::SCREEN_X), of_world(world::SCREEN_Y))"; case "Terraria.Main.screenWidth": return "(of_world(world::SCREEN_WIDTH) as i32)"; case "Terraria.Main.screenHeight": return "(of_world(world::SCREEN_HEIGHT) as i32)"; case "Terraria.Main.mouseX": return $"(({Me()}.cursor().0 - of_world(world::SCREEN_X)) as i32)"; case "Terraria.Main.mouseY": return $"(({Me()}.cursor().1 - of_world(world::SCREEN_Y)) as i32)";
			case "Terraria.Player.HeldItem": return E(r.Instance) + ".held()"; case "Terraria.Player.name": return $"Str::of(&name_of(names::PLAYER, {E(r.Instance)}.0, false))"; case "Terraria.Item.IsAir": return $"is_air({E(r.Instance)})";
			case "Terraria.Item.Name" or "Terraria.Item.HoverName": return $"Str::of(&name_of(names::ITEM, {E(r.Instance)}.kind(), false))"; case "Terraria.NPC.FullName" or "Terraria.NPC.TypeName" or "Terraria.NPC.GivenOrTypeName": return $"Str::of(&name_of(names::NPC, {E(r.Instance)}.kind(), false))";
			case "Terraria.ModLoader.ModKeybind.Current": return E(r.Instance) + ".down()"; case "Terraria.ModLoader.ModKeybind.JustPressed": return E(r.Instance) + ".fresh()"; case "Terraria.ModLoader.CommandCaller.Player": return E(r.Instance); case "string.Length": return E(r.Instance) + ".len()"; case "string.Empty": return "Str::of(\"\")"; case "Terraria.WorldGen.genRand" or "Terraria.Main.rand": return "The";
			case "Terraria.Tile.HasUnactuatedTile": return $"{{ let e_ = {E(r.Instance)}; e_.is(tile::HAS) && !e_.is(tile::ACTUATED) }}"; case "Terraria.Tile.BlockType": return $"shape({E(r.Instance)})";
			case "Terraria.GameContent.Generation.GenVars.copper" or "Terraria.WorldBuilding.GenVars.copper": return "(of_world(world::COPPER) as i32)"; case "Terraria.WorldBuilding.GenVars.iron": return "(of_world(world::IRON) as i32)"; case "Terraria.WorldBuilding.GenVars.silver": return "(of_world(world::SILVER) as i32)"; case "Terraria.WorldBuilding.GenVars.gold": return "(of_world(world::GOLD) as i32)";
			case "Terraria.WorldBuilding.GenVars.rockLayerLow" or "Terraria.WorldBuilding.GenVars.rockLayer": return "(of_world(world::ROCK) as f64)"; case "Terraria.WorldBuilding.GenVars.worldSurfaceLow" or "Terraria.WorldBuilding.GenVars.worldSurface": return "(of_world(world::SURFACE) as f64)";
		}
		if (of == "Color" && r.Instance == null) { var c = System.Drawing.Color.FromName(n); if (n == "Transparent") return "Rgb(0, 0, 0, 0)"; if (c.IsKnownColor) return $"Rgb({c.R}, {c.G}, {c.B}, 255)"; }
		if (r.Instance == null) return null; if (Unboxed(r.Instance).Type is not { } type) return null; if (m.ContainingType.BaseType?.Name == "EntityDefinition" || of == "EntityDefinition") return n == "Type" ? E(r.Instance) + ".kind()" : n is "IsUnloaded" ? "false" : null;
		if (r is IPropertyReferenceOperation { Arguments: { Length: 1 } x } && type.Name is "Span" or "ReadOnlySpan" or "List" or "IList" or "IReadOnlyList" or "Dictionary" or "IDictionary") return $"{E(r.Instance)}.at({E(x[0].Value)})"; if (r is IPropertyReferenceOperation { Property.IsIndexer: true, Arguments: { Length: 2 } xy } && type.Name == "Tilemap") return $"Tile::at({E(xy[0].Value)}, {E(xy[1].Value)})"; if (r is IPropertyReferenceOperation { Property.IsIndexer: true, Arguments: { Length: 1 } pt } && type.Name == "Tilemap") return $"{{ let p_ = {E(pt[0].Value)}; Tile::at(p_.0 as i32, p_.1 as i32) }}";
		if (type is IArrayTypeSymbol && n == "Length" && r.Instance is IFieldReferenceOperation { Field: { ContainingType.Name: "Main", Name: var many } } && many switch { "player" => 256, "npc" => 201, "projectile" => 1001, "item" => 401, "dust" => 6001, _ => 0 } is > 0 and var most) return most.ToString(); if (WideList(r) is { } whole) return whole; if (type is IArrayTypeSymbol && n == "Length" && WideLength(r.Instance) is { } long2) return long2; if (type is IArrayTypeSymbol && n == "Length") return $"{E(r.Instance)}.count()"; if (type.ContainingNamespace?.ToDisplayString() == "System.Collections.Generic") return n switch { "Count" => E(r.Instance) + ".count()", "Keys" => E(r.Instance) + ".keys()", "Values" => E(r.Instance) + ".values()", "Key" => E(r.Instance) + ".0" + (Copied(Type(r.Type, r)) ? "" : ".clone()"), "Value" => E(r.Instance) + ".1" + (Copied(Type(r.Type, r)) ? "" : ".clone()"), _ => null };
		if (type.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T) return n == "HasValue" ? $"({E(r.Instance)}).is_some()" : n == "Value" ? $"({E(r.Instance)}).unwrap()" : null;
		return null;
	}
	static readonly Dictionary<string, (string, char)> OfTile = new() { ["HasTile"] = ("HAS", 'b'), ["TileType"] = ("KIND", 'i'), ["WallType"] = ("WALL", 'i'), ["Slope"] = ("SLOPE", 'i'), ["IsHalfBlock"] = ("HALF", 'b'), ["TileFrameX"] = ("FRAME_X", 'i'), ["TileFrameY"] = ("FRAME_Y", 'i'), ["IsActuated"] = ("ACTUATED", 'b'), ["HasActuator"] = ("ACTUATOR", 'b'), ["TileColor"] = ("COLOR", 'i'), ["LiquidAmount"] = ("LIQUID", 'i'), ["LiquidType"] = ("LIQUID_KIND", 'i'), ["RedWire"] = ("RED_WIRE", 'b'), ["BlueWire"] = ("BLUE_WIRE", 'b'), ["GreenWire"] = ("GREEN_WIRE", 'b'), ["YellowWire"] = ("YELLOW_WIRE", 'b') };
	/// What the game lets a mod change of an item.
	static readonly HashSet<string> ItemChanges = new() { "stack", "damage", "defense", "crit", "knockBack", "useTime", "useAnimation", "shootSpeed", "value", "scale", "pick", "axe", "hammer", "autoReuse", "favorited", "rare", "maxStack", "shoot", "mana", "healLife", "healMana", "position", "velocity" };
	Place MorePlace(IOperation o)
	{
		if (WorldPlace(o) is { } world) return world; if (LandPlace(o) is { } land) return land;
		if (o is IInstanceReferenceOperation && IsOwn(o.Type) && o.Type.IsValueType) return inside.MethodKind == MethodKind.Constructor ? new("", "me.clone()", v => "me = " + v + ";") : new("", "me.clone()", v => throw new Unknown(o, "a structure that changes itself"));
		if (o is IDeclarationExpressionOperation { Expression: ILocalReferenceOperation l }) return P(l); if (o is IDiscardOperation or IDeclarationExpressionOperation { Expression: IDiscardOperation }) return new("", $"<{Type(o.Type, o)} as Default>::default()", v => $"let _ = {v};"); if (o is IMemberReferenceOperation own && OwnMember(own) is { } place) return place;
		if (o is IFieldReferenceOperation { Field: { Name: "X" or "Y" or "Width" or "Height", ContainingType.Name: "Rectangle" } } rf) { var p = Reached(rf.Instance); string i = rf.Field.Name switch { "X" => "0", "Y" => "1", "Width" => "2", _ => "3" }; return new(p.Pre, "(" + p.Get + ")." + i, v => $"{{ let mut p_ = {p.Get}; p_.{i} = {v}; {p.Set("p_")} }}"); }
		if (o is IArrayElementReferenceOperation { Indices.Length: 2 } g2 && !IsHouse(g2.ArrayReference.Type)) return new($"let l_ = {E(g2.ArrayReference)}; let i_ = {E(g2.Indices[0])} as i32; let j_ = {E(g2.Indices[1])} as i32;", "l_.at(i_, j_)", v => $"{{ let v_ = {v}; l_.put(i_, j_, v_); }}");
		if (o is IArrayElementReferenceOperation { Indices.Length: 1 } a && a.ArrayReference.Type is IArrayTypeSymbol && !(Bare(a.ArrayReference) is IMemberReferenceOperation { Member: { DeclaringSyntaxReferences.Length: 0 } and not IPropertySymbol { IsIndexer: true } }) && Head(Type(a.ArrayReference.Type, o)) == "List") return new($"let l_ = {E(a.ArrayReference)}; let i_ = {E(a.Indices[0])} as i32;", "l_.at(i_)", v => $"{{ let v_ = {v}; l_.put(i_, v_); }}");
		if (o is IPropertyReferenceOperation { Property.IsIndexer: true, Arguments: { Length: 1 } x } q && Head(Type(q.Instance.Type, o)) is "List" or "Dict") return new($"let l_ = {E(q.Instance)}; let i_ = {E(x[0].Value)};", "l_.at(i_.clone())", v => $"{{ let v_ = {v}; l_.put(i_.clone(), v_); }}");
		if (o is IPropertyReferenceOperation { Instance: { } eater, Property: { Name: "ConsumedManaCrystals" or "ConsumedLifeCrystals" or "ConsumedLifeFruit", ContainingType.Name: "Player" } food }) { int w = food.Name == "ConsumedManaCrystals" ? 0 : food.Name == "ConsumedLifeCrystals" ? 1 : 2; return new($"let e_ = {E(eater)};", $"eaten(e_, {w})", v => $"has_eaten(e_, {w}, {v});"); }
		if (o is IFieldReferenceOperation { Field: { Name: "X" or "Y", ContainingType.Name: "Point16" } } c16) { var p = Reached(c16.Instance); return new(p.Pre, $"(({p.Get}).{(c16.Field.Name == "X" ? 0 : 1)} as i16)", v => throw new Unknown(o, "a change of such a point")); }
		if (o is IFieldReferenceOperation { Field: { Name: "X" or "Y", ContainingType.Name: "Vector2D" }, Instance: IFieldReferenceOperation { Field.Name: "shimmerPosition" } } sp) return new("", $"(shimmer_place().{(sp.Field.Name == "X" ? 0 : 1)} as f64)", v => throw new Unknown(o, "another place of the shimmer"));
		if (o is IFieldReferenceOperation { Field: { Name: "X" or "Y", ContainingType.Name: "Point" } } c) { var p = Reached(c.Instance); string i = c.Field.Name == "X" ? "0" : "1"; return new(p.Pre, "(" + p.Get + ")." + i, v => $"{{ let mut p_ = {p.Get}; p_.{i} = {v}; {p.Set("p_")} }}"); }
		if (o is IMemberReferenceOperation { Instance: { } on, Member: { Name: "R" or "G" or "B" or "A", ContainingType.Name: "Color" } } h) { var p = Reached(on); string i = "RGBA".IndexOf(h.Member.Name).ToString(); return new(p.Pre, "(" + p.Get + ")." + i, v => $"{{ let mut p_ = {p.Get}; p_.{i} = {v}; {p.Set("p_")} }}"); }
		if (o is IPropertyReferenceOperation { Instance: { } tile, Property.ContainingType.Name: "Tile" or "LiquidData" or "TileWallWireStateData" } t && OfTile.TryGetValue(t.Property.Name, out var f))
		{
			string cast = Type(t.Property.Type is IPointerTypeSymbol ? t.Type : t.Type, o); if (Bare(tile) is IInvocationOperation { TargetMethod.Name: "Get", Instance: { } whole }) tile = whole; return new($"let e_ = {E(tile)};", f.Item2 == 'b' ? $"e_.is(tile::{f.Item1})" : cast == "i32" ? $"e_.whole(tile::{f.Item1})" : $"(e_.whole(tile::{f.Item1}) as {cast})", v => $"{{ let v_ = {v}; e_.put(tile::{f.Item1}, v_ as i32); }}");
		}
		return null;
	}

	// ---- Calls

	/// A call of what C# and tModLoader bring; null: not known here.
	string MoreCall(IInvocationOperation i)
	{
		var m = i.TargetMethod.ReducedFrom ?? i.TargetMethod; var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToArray(); string f = m.Name, c = m.ContainingType.Name, k = m.ContainingType.ToDisplayString(); string A(int n) => E(a[n]); string On() => E(i.Instance);
		if (WorldCall(i, m, a) is { } world) return world; if (LandCall(i) is { } land) return land; if (DrawnCall(i) is { } drawn) return drawn;
		// `GetInstance<Config>()`, the player's own part of a mod.
		if (f is "GetInstance" && c == "ModContent" && MoreType(m.TypeArguments[0], i) == "The") return "The"; if (f is "GetModPlayer" && a.Length == 0 || f is "GetGlobalNPC" or "GetGlobalProjectile" && a.Length == 0) return MoreType(m.TypeArguments[0], i) == "The" ? "The" : Young(m.TypeArguments[0], On());
		if (f is "TryGetModPlayer" or "TryGetGlobalNPC" or "TryGetGlobalProjectile" && a.Length == 1) return $"{{ {P(a[0]).Set(MoreType(m.TypeArguments[0], i) == "The" ? "The" : Young(m.TypeArguments[0], On()))} true }}"; if (f == "GetPacket" && c == "Mod") return "Packet::new()";
		if (f == "ToString" && a.Length == 0 && i.Instance != null) return i.Instance.Type.TypeKind == TypeKind.Enum ? throw new Unknown(i, "the name of a choice") : $"cat(&[&({E(Unboxed(i.Instance))})])"; if (f == "ToString" && a.Length == 1 && a[0].Type?.SpecialType == SpecialType.System_String && a[0].ConstantValue.Value is string how) return Formed(On(), how, i); if (f == "ToString" && a.Length == 1 && m.ContainingType.SpecialType is SpecialType.System_Single or SpecialType.System_Double or SpecialType.System_Int32 && FormedBy(On(), a[0]) is { } by1) return by1;
		if (f == "Equals" && i.Instance != null && a.Length == 1 && SymbolEqualityComparer.Default.Equals(Unboxed(a[0]).Type, i.Instance.Type)) return $"({On()} == {E(Unboxed(a[0]))})";
		// What tModLoader's own classes answer when a mod says nothing.
		if (i.Instance?.Syntax is BaseExpressionSyntax && k.StartsWith("Terraria.ModLoader.")) return m.ReturnsVoid ? "()" : Type(m.ReturnType, i) is var back && back == "bool" ? (Regex.IsMatch(f, "^(Can|Pre|Shoot|OnTileCollide|ConsumeItem)") ? "true" : "false") : back.StartsWith("Option<") ? "None" : throw new Unknown(i, k + "." + f + ", which is not known");
		// Other mods are not there.
		if (c == "ModLoader" && f is "HasMod" or "TryGetMod") return "false"; if (c == "Mod" && f == "TryFind") return "false";
		if (k == "string") return Texts(i, m, a); string head = null; IOperation[] rest = a; string on = null; string sort = null;
		if (k == "System.Linq.Enumerable") { head = Head(Type(a[0].Type, i)); on = E(a[0]); rest = a[1..]; if (head != "List") throw new Unknown(i, k + "." + f); }
		else if (k == "System.Array" && f is "IndexOf" or "Exists" or "Find" or "Sort" or "Reverse" && a[0].Type is IArrayTypeSymbol) { head = "List"; on = E(a[0]); rest = a[1..]; }
		else if (i.Instance != null && m.ContainingNamespace?.ToDisplayString() is "System.Collections.Generic") { sort = i.Instance.Type.Name; head = Head(Type(i.Instance.Type, i)); on = On(); }
		if (head != null && Listed(i, f, head, sort, on, rest) is { } listed) return listed;
		switch (c + "." + f)
		{
			case "ModPacket.Send": return $"{On()}.send({A(0)}, {A(1)})"; case "BinaryWriter.Write" when Type(i.Instance.Type, i) == "Packet": return $"{On()}.write({A(0)})"; case "Utils.WriteVector2": return $"{A(0)}.write({A(1)})"; case "Utils.ReadVector2": return $"{A(0)}.read::<V2>()";
			case "BinaryReader.ReadByte" or "BinaryReader.ReadSByte" or "BinaryReader.ReadInt16" or "BinaryReader.ReadUInt16" or "BinaryReader.ReadInt32" or "BinaryReader.ReadUInt32" or "BinaryReader.ReadInt64" or "BinaryReader.ReadUInt64" or "BinaryReader.ReadSingle" or "BinaryReader.ReadDouble" or "BinaryReader.ReadBoolean" or "BinaryReader.ReadString": return $"{On()}.read::<{Type(m.ReturnType, i)}>()";
			case "Framing.GetTileSafely" when a.Length == 2: return $"Tile::at({A(0)}, {A(1)})"; case "Framing.GetTileSafely" when Type(a[0].Type, i) == "Pt": return $"{{ let p_ = {A(0)}; Tile::at(p_.0, p_.1) }}"; case "Framing.GetTileSafely" when Type(a[0].Type, i) == "V2": return $"{{ let p_ = ({A(0)}).tile_pt(); Tile::at(p_.0, p_.1) }}"; case "Tile.ResetToType": return $"{{ let e_ = {On()}; e_.put(tile::HAS, true); e_.put(tile::KIND, {A(0)} as i32); e_.put(tile::SLOPE, 0); e_.put(tile::HALF, false); }}";
			case "WorldGen.InWorld" when a.Length == 3: return $"in_world({A(0)}, {A(1)}, {A(2)})"; case "WorldGen.SquareTileFrame": return $"frame_tile({A(0)}, {A(1)})"; case "WorldGen.SolidTile" when a.Length >= 2 && a[1].Type.SpecialType == SpecialType.System_Int32: return $"is_solid({A(0)}, {A(1)})"; case "WorldGen.SolidOrSlopedTile" when a.Length == 1: return $"solid_or_sloped({A(0)})"; case "WorldGen.SolidOrSlopedTile" when a.Length == 2: return $"solid_or_sloped(Tile::at({A(0)}, {A(1)}))";
			case "WorldGen.KillTile" when Value(a[2]) is false && Value(a[3]) is false: return $"remove_tile({A(0)}, {A(1)}, !{A(4)})"; case "WorldGen.PlaceTile": Report.Note(Where(inside), "a tile is put only where a player could put it"); return $"put_tile({A(0)}, {A(1)}, {A(2)})"; case "WorldGen.OreRunner" when a.Length == 5: return $"dig_vein({A(0)}, {A(1)}, {A(2)}, {A(3)}, {A(4)} as i32)";
			case "WorldGen.TileRunner" when Value(a[4]) is null or >= 0: Report.Note(Where(inside), "its veins are made as those of hard worlds: only in stone and earth"); return $"dig_vein({A(0)}, {A(1)}, {A(2)} as f64, {A(3)}, {A(4)})";
			case "NetMessage.SendData" when Value(a[0]) is 17 && Value(a[4]) is 0: return $"tell_tiles({A(5)} as i32, {A(6)} as i32, 1, true)"; case "NetMessage.SendTileSquare" when a.Length == 5: return $"tell_tiles({A(1)}, {A(2)}, {A(3)}, false)"; case "NetMessage.SendTileSquare" when a.Length == 4: return $"tell_tiles({A(1)}, {A(2)}, 1, false)"; case "NetMessage.SendTileSquare" when a.Length == 6: return $"{{ let (x_, y_, w_, h_) = ({A(1)}, {A(2)}, {A(3)}, {A(4)}); tell_tiles(x_ + (w_ - 1) / 2, y_ + (h_ - 1) / 2, w_.max(h_), false) }}";
			case "Main.NewText" when a.Length == 4: return $"say({A(0)}, Rgb({A(1)}, {A(2)}, {A(3)}, 255))"; case "Main.NewText" when a.Length == 2: return $"say({E(Unboxed(a[0]))}, {(a[1].ConstantValue is { HasValue: true, Value: null } || Bare(a[1]) is IDefaultValueOperation ? "Rgb(255, 255, 255, 255)" : E(Maybe(a[1]) ?? Bare(a[1])))})"; case "ChatHelper.BroadcastChatMessage" when Bare(a[0]) is IInvocationOperation { TargetMethod.Name: "FromLiteral" } t: return $"tell_all({E(t.Arguments[0].Value)}.text(), {A(1)}.whole())";
			case "CommandCaller.Reply": return $"tell_all({A(0)}.text(), {(Bare(a[1]) is IDefaultValueOperation ? "u32::MAX" : A(1) + ".whole()")})"; case "Lang.GetMapObjectName" when Bare(a[0]) is IInvocationOperation { TargetMethod.Name: "TileToLookup" } t: return $"Str::of(&name_of(names::TILE, {E(t.Arguments[0].Value)}, false))"; case "Lang.GetItemNameValue": return $"Str::of(&name_of(names::ITEM, {A(0)}, false))"; case "Lang.GetNPCNameValue": return $"Str::of(&name_of(names::NPC, {A(0)}, false))";
			case "IdDictionary.GetName" when i.Instance is IFieldReferenceOperation { Field: { Name: "Search", ContainingType.Name: var of } } && of is "TileID" or "ItemID" or "NPCID": return $"Str::of(&name_of(names::{of[..^2].ToUpperInvariant()}, {A(0)}, true))"; case "Language.GetTextValue" when Bare(a[0]).ConstantValue.Value is string key && texts.TryGetValue(key, out string words): return Said(words, a.Length == 1 ? a[1..] : a.Length == 2 && Bare(a[1]) is IArrayCreationOperation { Initializer: { } more } ? more.ElementValues.ToArray() : a[1..], i);
			case "Utils.ToTileCoordinates": return $"({A(0)}).tile_pt()"; case "Utils.ToPoint": return $"({A(0)}).pt()"; case "Utils.ToVector2" when Type(a[0].Type, i) == "Pt": return $"({A(0)}).v2()"; case "Utils.ToWorldCoordinates" when a.Length == 3 && Type(a[0].Type, i) == "Pt": return $"(({A(0)}).v2() * 16.0 + V2({A(1)}, {A(2)}))"; case "Color.Lerp": return $"({A(0)}).lerp({A(1)}, {A(2)})"; case "Color.op_Multiply": return $"({A(0)} * {A(1)})";
			case "Player.Spawn": return $"{On()}.go_home(0)"; case "Player.MagicConch": return $"{On()}.go_home(1)"; case "Player.DemonConch": return $"{On()}.go_home(2)"; case "Player.Teleport": return $"{{ let p_ = {On()}; let v_ = {A(0)}; p_.teleport((v_.0, v_.1), {A(1)}) }}"; case "Item.TurnToAir": return $"{On()}.put(item::STACK, 0)"; case "NPCKillsTracker.GetKillCount" when Thing(a[0].Type) == "NPC": return $"kills_of({A(0)})";
			case "Array.Empty": return $"List::<{Type(m.TypeArguments[0], i)}>::new()"; case "Random.Next" or "Random.NextDouble" or "Random.NextSingle": return f != "Next" ? (f == "NextDouble" ? "next_double()" : "next_float()") : a.Length == 0 ? "next()" : a.Length == 1 ? $"random_below({A(0)})" : $"between({A(0)}, {A(1)})";
			case "ILog.Info" or "ILog.Warn" or "ILog.Error" or "ILog.Debug" or "Console.WriteLine" when a.Length == 1: return $"tell(&({E(Unboxed(a[0]))}).show())"; case "Convert.ToInt32" when Type(a[0].Type, i) == "bool": return $"({A(0)} as i32)"; case "Int32.Parse" when a.Length == 1: return $"({A(0)}).whole().expect(\"a number\")"; case "Int32.TryParse" when a.Length == 2: { var p = P(a[1]); return $"{{ let v_ = ({A(0)}).whole(); {p.Pre} {p.Set("v_.unwrap_or(0)")} v_.is_some() }}"; }
		}
		return null;
	}
	string Said(string words, IOperation[] with, IOperation at)
	{
		if (words.Contains("{$")) throw new Unknown(at, "a text made of others"); var parts = Regex.Split(words, @"\{(\d+)\}"); if (parts.Length == 1) return $"Str::of({Table.Text(words)})"; return "cat(&[" + string.Join(", ", parts.Select((p, i) => i % 2 == 0 ? $"&{Table.Text(p)}.to_string()" : int.Parse(p) < with.Length ? $"&({E(Unboxed(with[int.Parse(p)]))})" : throw new Unknown(at, "a text with more places than words"))) + "])";
	}
	string Texts(IInvocationOperation i, IMethodSymbol m, IOperation[] a)
	{
		string A(int n) => a[n].Type?.SpecialType == SpecialType.System_Char ? $"cat(&[&({E(a[n])})])" : E(a[n]); string on = i.Instance == null ? null : E(i.Instance);
		switch (m.Name)
		{
			case "IsNullOrEmpty": return $"({A(0)}).is_empty()"; case "IsNullOrWhiteSpace": return $"({A(0)}).is_blank()"; case "StartsWith" when a.Length == 1: return $"{on}.starts({A(0)})"; case "EndsWith" when a.Length == 1: return $"{on}.ends({A(0)})"; case "Contains" when a.Length == 1: return $"{on}.has({A(0)})"; case "IndexOf" when a.Length == 1: return $"{on}.find({A(0)})";
			case "ToLower" or "ToLowerInvariant": return on + ".lower()"; case "ToUpper" or "ToUpperInvariant": return on + ".upper()"; case "Trim" when a.Length == 0: return on + ".trim()"; case "Replace" when a.Length == 2: return $"{on}.replace({A(0)}, {A(1)})"; case "Substring": return a.Length == 1 ? $"{on}.rest({A(0)})" : $"{on}.cut({A(0)}, {A(1)})";
			case "Split" when a[0].Type.SpecialType == SpecialType.System_Char && (a.Length == 1 || Value(a[1]) is 0): return $"{on}.split({A(0)})"; case "Join" when a.Length == 2 && Type(a[1].Type, i) == "List<Str>": return $"Str::join({A(0)}, {A(1)})"; case "Concat" when a.All(x => x.Type.SpecialType is SpecialType.System_String or SpecialType.System_Object): return $"cat(&[{string.Join(", ", a.Select(x => $"&({E(Unboxed(x))})"))}])"; case "Equals" when a.Length == 1: return $"({on} == {A(0)})";
			case "Equals" when a.Length == 2 && i.Instance != null: return Value(a[1]) is 1 or 3 or 5 ? $"{on}.same_word(&{A(0)})" : $"({on} == {A(0)})"; case "Format" when a[0].ConstantValue.Value is string words && a.Length > 1 && a[1].Type is not IArrayTypeSymbol && !Regex.IsMatch(words, @"\{\d+[:,]|\{\{"): return Said(words, a[1..], i);
		}
		throw new Unknown(i, "string." + m.Name + ", which is not known");
	}
	string Listed(IInvocationOperation i, string f, string head, string sort, string on, IOperation[] a)
	{
		string A(int n) => E(a[n]); string None() => $"<{Type(i.Type, i)}>::default()"; bool Fun(int n) => a.Length > n && a[n].Type is INamedTypeSymbol { TypeKind: TypeKind.Delegate } d && d.DelegateInvokeMethod.Parameters.Length == 1;
		switch (head)
		{
			case "List":
				if (a.Length > 1 && f is "Exists" or "Find") return null;
				switch (f)
				{
					case "Add": return $"{on}.add({Stays(A(0), a[0].Type)})"; case "AddRange": return $"{on}.add_all({A(0)})"; case "Insert": return $"{on}.insert({A(0)}, {A(1)})"; case "Remove": return $"{on}.remove({A(0)})"; case "RemoveAt": return $"{on}.remove_at({A(0)})"; case "RemoveAll": return $"{on}.remove_where({A(0)})"; case "Clear": return on + ".clear()"; case "Contains" when a.Length == 1: return $"{on}.has({A(0)})";
					case "Exists": return $"{on}.any({A(0)})"; case "TrueForAll" or "All": return $"{on}.every({A(0)})"; case "Find": return $"{on}.find({A(0)}, {None()})"; case "FindLast": return $"{on}.find_last({A(0)}, {None()})"; case "FindIndex" when a.Length == 1: return $"{on}.find_index({A(0)})"; case "IndexOf" when a.Length == 1: return $"{on}.index_of({A(0)})"; case "ForEach" when Fun(0): return $"{on}.each({A(0)})"; case "Reverse" when a.Length == 0: return i.Type.SpecialType == SpecialType.System_Void ? on + ".reverse()" : $"{{ let l_ = {on}.copy(); l_.reverse(); l_ }}";
					case "Sort" when a.Length == 0: return on + ".sort()"; case "ToArray" or "ToList" or "AsEnumerable": return on + ".copy()"; case "Any": return a.Length == 0 ? $"({on}.count() > 0)" : $"{on}.any({A(0)})"; case "Count": return a.Length == 0 ? on + ".count()" : $"{on}.count_of({A(0)})"; case "First": return a.Length == 0 ? on + ".first()" : $"{on}.only({A(0)}).first()"; case "Last": return a.Length == 0 ? on + ".last()" : $"{on}.only({A(0)}).last()";
					case "ElementAt" when a.Length == 1: return $"{on}.at({A(0)})";
					case "FirstOrDefault" when a.Length == 0 || Fun(0): return $"{on}.find({(a.Length == 0 ? "|_| true" : A(0))}, {None()})"; case "LastOrDefault" when a.Length == 0 || Fun(0): return $"{on}.find_last({(a.Length == 0 ? "|_| true" : A(0))}, {None()})"; case "Where" when Fun(0): return $"{on}.only({A(0)})"; case "Select" when Fun(0): return $"{on}.made({A(0)})"; case "OrderBy" or "OrderByDescending" when a.Length == 1: return $"{on}.by({A(0)}, {(f == "OrderBy" ? "false" : "true")})"; case "Skip": return $"{on}.skip({A(0)})"; case "Take" when a[0].Type.SpecialType == SpecialType.System_Int32: return $"{on}.take({A(0)})";
					case "Sum": return a.Length == 0 ? on + ".sum()" : $"{on}.made({A(0)}).sum()"; case "Max": return a.Length == 0 ? on + ".most()" : $"{on}.made({A(0)}).most()"; case "Min": return a.Length == 0 ? on + ".least()" : $"{on}.made({A(0)}).least()"; case "Distinct" when a.Length == 0: return $"List::of(Set::of({on}.all()).all())"; case "Concat": return $"{{ let l_ = {on}.copy(); l_.add_all({A(0)}); l_ }}"; case "ToHashSet" when a.Length == 0: return $"Set::of({on}.all())";
				}
				break;
			case "Queue": switch (f) { case "Enqueue": return $"{on}.add({A(0)})"; case "Push": return $"{on}.push({A(0)})"; case "Dequeue" or "Pop": return on + ".next()"; case "Peek": return on + ".peek()"; case "Clear": return on + ".clear()"; case "Contains": return $"{on}.has({A(0)})"; case "ToArray": return $"List::of({on}.all())"; case "TryDequeue" or "TryPop": { var p = P(a[0]); return $"{{ let v_ = {on}.try_next(); let some_ = v_.is_some(); {p.Pre} {p.Set("v_.unwrap_or_default()")} some_ }}"; } } break;
			case "Set": switch (f) { case "Add": return $"{on}.add({A(0)})"; case "Contains": return $"{on}.has({A(0)})"; case "Remove": return $"{on}.remove({A(0)})"; case "Clear": return on + ".clear()"; case "UnionWith": return $"{on}.add_all(({A(0)}).all())"; } break;
			case "Dict": switch (f) { case "Add": return $"{on}.add({A(0)}, {A(1)})"; case "TryAdd": return $"{on}.try_add({A(0)}, {A(1)})"; case "ContainsKey": return $"{on}.has({A(0)})"; case "Remove" when a.Length == 1: return $"{on}.remove({A(0)})"; case "Clear": return on + ".clear()"; case "GetValueOrDefault" when a.Length == 1: return $"{on}.get({A(0)}).unwrap_or_default()"; case "TryGetValue": { var p = P(a[1]); return $"{{ let v_ = {on}.get({A(0)}); let some_ = v_.is_some(); {p.Pre} {p.Set("v_.unwrap_or_default()")} some_ }}"; } } break;
		}
		throw new Unknown(i, $"{i.TargetMethod.ContainingType.Name}.{f}, which is not known");
	}

	/// Variables that are made in the middle of an expression (`out var x`, `is T x`) stand before the statement.
	string Hoisted(IOperation o)
	{
		var b = new StringBuilder(); void Go(IOperation x)
		{
			if (x == null || x is IBlockOperation or IAnonymousFunctionOperation) return; if (x is IDeclarationExpressionOperation { Expression: ILocalReferenceOperation l }) b.Append($"let mut {Id(l.Local.Name)}: {Type(l.Local.Type, x)} = Default::default();\n"); if ((x is IDeclarationPatternOperation { DeclaredSymbol: ILocalSymbol p1 } ? p1 : x is IRecursivePatternOperation { DeclaredSymbol: ILocalSymbol p2 } ? p2 : null) is { } p) b.Append($"let mut {Id(p.Name)}: {Type(p.Type, x)} = Default::default();\n");
			foreach (var c in x.ChildOperations) if (!(x is IConditionalOperation { Type: null } or ILoopOperation or ISwitchOperation) || c is not (IExpressionStatementOperation or IConditionalOperation { Type: null } or ILoopOperation or IReturnOperation or IBranchOperation or ISwitchCaseOperation or ISwitchOperation)) Go(c);
		}
		Go(o); return b.ToString();
	}
	/// Statements that say what the port knows already: which key is which, where the only one of a class is.
	bool Idle(IOperation o)
	{
		o = Bare(o); if (o is IAssignmentOperation { Target: IMemberReferenceOperation { Member.ContainingType.Name: "GenerationProgress" } } || o is IInvocationOperation { TargetMethod.ContainingType.Name: "GenerationProgress" }) return true; if (o is ISimpleAssignmentOperation { Target: IMemberReferenceOperation t } a && t.Member.DeclaringSyntaxReferences.Length > 0) { if (keys.ContainsKey(t.Member)) return true; if (Kind(TypeOf(t.Member)) != null && MoreType(TypeOf(t.Member), o) == "The") return true; }
		return o is IInvocationOperation { TargetMethod: { Name: "RegisterKeybind", ContainingType.Name: "KeybindLoader" } };
	}
}
