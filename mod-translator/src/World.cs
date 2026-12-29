// How mods make worlds: `WorldUtils.Gen` with vanilla's shapes, steps and conditions and the mod's own, chests, protected places, and the steps given to the
// generator as functions. What it all becomes is in rt/src/build.rs.
using System; using System.Collections.Generic; using System.Linq; using System.Text;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	static readonly Dictionary<string, string> Builders = new() { ["GenAction"] = "Step", ["GenCondition"] = "When", ["GenShape"] = "Shape", ["GenModShape"] = "Shape", ["GenSearch"] = "Search", ["ShapeData"] = "Points", ["StructureMap"] = "Land" };
	static string MakingOf(ITypeSymbol t) { for (; t != null; t = t.BaseType) if (t.DeclaringSyntaxReferences.Length == 0 && Builders.TryGetValue(t.Name, out string s) && t.ContainingNamespace?.ToDisplayString() == "Terraria.WorldBuilding") return s; return null; }
	/// Classes of tModLoader and vanilla that a mod's own may build on: what these bring is known.
	static bool MayBeKind(ITypeSymbol t) => t?.Name is "GenPass" or "GenAction" or "GenCondition" or "GenShape" or "MicroBiome" or "GenStructure" && t.DeclaringSyntaxReferences.Length == 0;
	string WorldType(ITypeSymbol t, IOperation at)
	{
		if (IsHouse(t)) return Houses != null ? "House" : null; if (t.DeclaringSyntaxReferences.Length > 0) return null; if (MakingOf(t) is { } made) return made; string s = t.ToDisplayString();
		if (t is INamedTypeSymbol { Name: "Ref", TypeArguments: { Length: 1 } a } && t.ContainingNamespace.Name == "Terraria") return $"Held<{Type(a[0], at)}>"; if (t is INamedTypeSymbol { Name: "KeyCollection" or "ValueCollection", ContainingType: { Name: "Dictionary", TypeArguments: { Length: 2 } kv } }) return $"List<{Type(kv[t.Name == "KeyCollection" ? 0 : 1], at)}>"; return s switch { "Terraria.Chest" => "Chest", "Terraria.DataStructures.DrawData" => "Sketch", _ => null };
	}
	/// A step, condition or shape of the mod's own, as what the generator's parts take.
	string AsMade(IOperation o)
	{
		if (Bare(o) is not { } b || !IsOwn(b.Type) || MakingOf(b.Type) is not ("Step" or "When" or "Shape") || Bare(b) is IInvocationOperation) return null; string kind = MakingOf(b.Type), f = kind switch { "Step" => "Apply", "When" => "CheckValidity", _ => "Perform" };
		if (Own((INamedTypeSymbol)b.Type, f) is not { } m) throw new Unknown(o, "it has no " + f); string of = Type(b.Type, o);
		return kind switch
		{
			"Step" => $"{{ let own_: {of} = {E(b)}; Step::own(move |o_, x_, y_| {{ let me = own_.clone(); {Own(m, null, new[] { "o_", "x_", "y_", "List::new()" }, o)} }}) }}",
			"When" => $"{{ let own_: {of} = {E(b)}; When::own(move |x_, y_| {{ let me = own_.clone(); {Own(m, null, new[] { "x_", "y_" }, o)} }}) }}",
			_ => $"{{ let own_: {of} = {E(b)}; Shape::own(move |o_, s_| {{ let me = own_.clone(); {Own(m, null, new[] { "o_", "s_.clone()" }, o)} }}) }}"
		};
	}
	string WorldMade(IObjectCreationOperation n)
	{
		if (n.Type.DeclaringSyntaxReferences.Length > 0) return null; string t = n.Type.Name, of = n.Type.ContainingType?.Name; var a = n.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToArray(); string A(int i) => E(a[i]); string I(int i) => $"({A(i)}) as i32"; string D(int i) => $"({A(i)}) as f64"; int k = a.Length;
		if (t == "DrawData")
		{
			var g = n.Arguments.ToDictionary(x => x.Parameter.Name, x => x.Value); if (k == 0) return "Sketch::default()"; IOperation Of(string name) => g.GetValueOrDefault(name); string V(string name, string none) => Of(name) is { } v ? E(v) : none; string part = Of("sourceRect") is { } src ? E(src) : "None", flip = V("effect", "0") + " as i32";
			if (Of("destinationRectangle") is { } box) return $"Sketch::within({E(Of("texture"))}, {E(box)}, {part}, {E(Of("color"))}, {V("rotation", "0.0")}, {V("origin", "V2(0.0, 0.0)")}, {flip})";
			string z = Of("scale") is not { } big ? "V2(1.0, 1.0)" : big.Type.Name == "Vector2" ? E(big) : $"{{ let v_ = {E(big)}; V2(v_, v_) }}"; return $"Sketch {{ pic: {E(Of("texture"))}, at: {E(Of("position"))}, part: {part}, color: {E(Of("color"))}, turn: {V("rotation", "0.0")}, from: {V("origin", "V2(0.0, 0.0)")}, scale: {z}, flip: {flip}, within: None }}";
		}
		if (t == "Ref" && n.Type.ContainingNamespace.Name == "Terraria") return $"Held::of({(k == 0 ? "Default::default()" : A(0))})"; if (MakingOf(n.Type) is not { } made) return null; if (t == "ShapeData") return k == 0 ? "Points::new()" : $"({A(0)}).copy()"; if (t == "StructureMap") return "Land";
		string Numbers(int i) => $"List::<i32>::of(({A(i)}).all().into_iter().map(|v_| v_ as i32).collect())"; bool wide = k > 0 && a[0].Type is INamedTypeSymbol { Name: "Rectangle" };
		if (t == "ShapeRoot") return $"Shape::root({D(0)}, {(k > 1 ? D(1) : "10.0")}, {(k > 2 ? D(2) : "4.0")}, {(k > 3 ? D(3) : "1.0")})";
		string r = (of + "." + t, k) switch
		{
			("Shapes.Circle", 1) => $"{{ let r_ = {I(0)}; Shape::circle(r_, r_) }}", ("Shapes.Circle", 2) => $"Shape::circle({A(0)}, {A(1)})", ("Shapes.HalfCircle", 2) => $"Shape::half_circle({A(0)}, {A(1)})", ("Shapes.HalfCircle", 1) => $"Shape::half_circle({A(0)}, false)",
			("Shapes.Rectangle", 1) when wide => $"Shape::rectangle({A(0)})", ("Shapes.Rectangle", 2) => $"Shape::rectangle(Rect(0, 0, {A(0)}, {A(1)}))", ("Shapes.Mound", 2) => $"Shape::mound({A(0)}, {A(1)})", ("Shapes.Slime", 1) => $"Shape::slime({A(0)}, 1.0, 1.0)", ("Shapes.Slime", 3) => $"Shape::slime({A(0)}, {D(1)}, {D(2)})",
			("ModShapes.All", 1) => $"Shape::of_points({A(0)})", ("ModShapes.OuterOutline", 3) => $"Shape::outer({A(0)}, {A(1)}, {A(2)})", ("ModShapes.InnerOutline", 2) => $"Shape::inner({A(0)}, {A(1)})",
			("Searches.Left", 1) => $"Search::line(-1, 0, {A(0)})", ("Searches.Right", 1) => $"Search::line(1, 0, {A(0)})", ("Searches.Down", 1) => $"Search::line(0, 1, {A(0)})", ("Searches.Up", 1) => $"Search::line(0, -1, {A(0)})", ("Searches.Rectangle", 2) => $"Search::rectangle({A(0)}, {A(1)})",
			("Conditions.IsTile", 1) => $"When::is_tile({Numbers(0)})", ("Conditions.Continue", 0) => "When::plain(false)", ("Conditions.BoolCheck", 1) => $"When::plain({A(0)})", ("Conditions.InWorld", 1) => $"When::inside({A(0)})", ("Conditions.IsSolid", 0) => "When::solid()", ("Conditions.HasLava", 0) => "When::lava()", ("Conditions.NotNull", 0) => "When::plain(true)",
			("Actions.ContinueWrapper", 1) => $"Step::going_on({A(0)})", ("Actions.Count" or "Actions.Scanner", 1) => $"Step::counts({A(0)})", ("Actions.Blank", 0) => "Step::blank()", ("Actions.Clear", 0) => "Step::clear()", ("Actions.ClearTile", 1) => $"Step::clear_tile({A(0)})", ("Actions.ClearWall", 1) => $"Step::clear_wall({A(0)})", ("Actions.RemoveWall", 0) => "Step::clear_wall(false)",
			("Actions.HalfBlock" or "Actions.SetHalfTile", 1) => $"Step::half({A(0)})", ("Actions.SetTile", 4) => $"Step::set_tile({I(0)}, {A(1)}, {A(2)}, {A(3)})", ("Actions.SetTile", 3) => $"Step::set_tile({I(0)}, {A(1)}, {A(2)}, true)", ("Actions.SetTileKeepWall", 3) => $"Step::set_keeping_wall({I(0)}, {A(1)}, {A(2)})", ("Actions.SetSlope", 1) => $"Step::slope({A(0)})", ("Actions.SetTilePaint", 1) when Maybe(a[0]) == null => $"Step::paint({I(0)})",
			("Actions.PlaceTile", 2) => $"Step::place_tile({I(0)}, {A(1)})", ("Actions.PlaceWall", 2 or 1) => $"Step::place_wall({I(0)})", ("Actions.SetLiquid", 2) => $"Step::liquid({A(0)}, {I(1)})", ("Actions.SwapSolidTile", 1) => $"Step::swap_solid({I(0)})", ("Actions.SetFrames", 1) => $"Step::frames({A(0)})", ("Actions.Smooth", 1) => $"Step::smooth({A(0)})",
			("Modifiers.ShapeScale", 1) => $"Step::scale({A(0)})", ("Modifiers.Expand", 1) => $"{{ let e_ = {I(0)}; Step::expand(e_, e_) }}", ("Modifiers.Expand", 2) => $"Step::expand({A(0)}, {A(1)})", ("Modifiers.RadialDither", 2) => $"Step::dither_out({D(0)}, {D(1)})", ("Modifiers.Blotches", 2) => $"{{ let b_ = {I(0)}; Step::blotches(b_, b_, b_, b_, {D(1)}) }}",
			("Modifiers.Blotches", 3) => $"{{ let (a_, b_) = ({I(0)}, {I(1)}); Step::blotches(a_, b_, a_, b_, {D(2)}) }}", ("Modifiers.Blotches", 5) => $"Step::blotches({A(0)}, {A(1)}, {A(2)}, {A(3)}, {D(4)})", ("Modifiers.InShape", 1) => $"Step::in_shape({A(0)}, true)", ("Modifiers.NotInShape", 1) => $"Step::in_shape({A(0)}, false)", ("Modifiers.Conditions", 1) => $"Step::when({A(0)})",
			("Modifiers.OnlyWalls", 1) => $"Step::only_walls({Numbers(0)})", ("Modifiers.SkipWalls", 1) => $"Step::skip_walls({Numbers(0)})", ("Modifiers.OnlyTiles", 1) => $"Step::only_tiles({Numbers(0)})", ("Modifiers.SkipTiles", 1) => $"Step::skip_tiles({Numbers(0)})", ("Modifiers.IsTouching", 2) => $"Step::touching({A(0)}, {Numbers(1)}, true)", ("Modifiers.NotTouching", 2) => $"Step::touching({A(0)}, {Numbers(1)}, false)", ("Modifiers.IsTouchingAir", 1) => $"Step::touching_air({A(0)})",
			("Modifiers.HasLiquid", 2) => $"Step::has_liquid({A(0)}, {A(1)})", ("Modifiers.NoLiquid", 1) => $"Step::no_liquid({A(0)})", ("Modifiers.IsAboveHeight", 2) => $"Step::above({A(0)}, {A(1)})", ("Modifiers.IsBelowHeight", 2) => $"Step::below({A(0)}, {A(1)})", ("Modifiers.IsEmpty", 0) => "Step::is_empty()", ("Modifiers.IsSolid", 0) => "Step::solid(true)", ("Modifiers.IsNotSolid", 0) => "Step::solid(false)",
			("Modifiers.RectangleMask", 4) => $"Step::within({A(0)}, {A(1)}, {A(2)}, {A(3)})", ("Modifiers.Offset", 2) => $"Step::offset({A(0)}, {A(1)})", ("Modifiers.Dither", 1) => $"Step::dither({D(0)})", ("Modifiers.Flip", 2) => $"Step::flip({A(0)}, {A(1)})", _ => null
		};
		return r ?? throw new Unknown(n, $"{of}.{t}, which is not known");
	}
	/// Names that only the compiler can write become ordinary ones, what stands for the blocks of extensions of C# 14 is taken out (their functions stand beside it as they
	/// always did), and lists that cannot be changed are plain ones. One such name would make all that follows in its file unknown.
	public static string Plain(string source)
	{
		var r = new StringBuilder(source.Length); var lines = source.Split('\n');
		for (int i = 0; i < lines.Length; i++)
		{
			string l = lines[i]; if (!l.Contains("class <")) { r.Append(l).Append('\n'); continue; }
			int deep = l.Length - l.TrimStart('\t').Length; string end = new string('\t', deep) + "}"; if (!l.Contains("<G>$") && !l.Contains("<>z__")) { r.Append(l).Append('\n'); continue; }
			// The attributes above it go too.
			for (int n = r.Length; ; n = r.Length) { int from = r.ToString(Math.Max(0, n - 400), Math.Min(400, n)).TrimEnd('\n').LastIndexOf('\n') + 1 + Math.Max(0, n - 400); if (r.ToString(from, n - from).Trim() is not { } last || !last.StartsWith("[") || !last.EndsWith("]")) break; r.Length = from; }
			while (i < lines.Length && lines[i].TrimEnd('\r') != end) i++;
		}
		string s = r.ToString(); foreach (string list in new[] { "new <>z__ReadOnlyArray<", "new <>z__ReadOnlySingleElementList<" }) for (int at; (at = s.IndexOf(list)) >= 0;)
		{
			int open = at + list.Length, close = open, deep = 1; for (; deep > 0; close++) deep += s[close] == '<' ? 1 : s[close] == '>' ? -1 : 0; string of = s[open..(close - 1)];
			int end = close + 1; for (deep = 1; deep > 0; end++) deep += s[end] is '(' ? 1 : s[end] is ')' ? -1 : 0; string what = s[(close + 1)..(end - 1)]; s = s[..at] + (list.Contains("Single") ? $"new {of}[1] {{ {what} }}" : $"({what})") + s[end..];
		}
		return System.Text.RegularExpressions.Regex.Replace(s, @"<(\w+)>(?=k__|[0-9A-F]{40})", "$1_");
	}
	/// A class of the mod that is a kind of list holds one instead, and hands on what is asked of it.
	public static string AsLists(string source) => Lists(System.Text.RegularExpressions.Regex.Replace(source, @"\(object (\w+)\)(\s*\{\s*)(\w+) (\w+) = \(\3\)\1;", m => System.Text.RegularExpressions.Regex.IsMatch(m.Groups[3].Value, "^(Point|Vector2|int)$") ? $"({m.Groups[3].Value} {m.Groups[1].Value}){m.Groups[2].Value}{m.Groups[3].Value} {m.Groups[4].Value} = {m.Groups[1].Value};" : m.Value));
	static string Lists(string source) => System.Text.RegularExpressions.Regex.Replace(source, @"(\bclass \w+) : List<([\w.]+)>(\s*)\{", m => { string t = m.Groups[2].Value; return $"{m.Groups[1].Value}{m.Groups[3].Value}{{ public List<{t}> AllOfIt = new List<{t}>(); public int Count => AllOfIt.Count; public void Add({t} one) {{ AllOfIt.Add(one); }} public void Clear() {{ AllOfIt.Clear(); }} public {t} this[int n] {{ get {{ return AllOfIt[n]; }} set {{ AllOfIt[n] = value; }} }} public List<{t}>.Enumerator GetEnumerator() {{ return AllOfIt.GetEnumerator(); }}"; });
	static bool IsList(ITypeSymbol t) => t is INamedTypeSymbol { DeclaringSyntaxReferences.Length: > 0 } && t.GetMembers("AllOfIt").Length == 1;
	/// A slot of a chest: `chest.item[i]`.
	string Slot(IOperation o) => Bare(o) is IArrayElementReferenceOperation { Indices.Length: 1 } a && Bank(Bare(a.ArrayReference)) == null && Bare(a.ArrayReference) is IFieldReferenceOperation { Field: { Name: "item", ContainingType.Name: "Chest" }, Instance: { } c } ? $"InChest(({E(c)}).0, {E(a.Indices[0])} as i32)" : null;
	/// What is read, and how it is written.
	Place WorldPlace(IOperation o)
	{
		if (Bare(o) is IArrayElementReferenceOperation { Indices.Length: 1 } hit && Bare(hit.ArrayReference) is IArrayElementReferenceOperation { Indices.Length: 1 } hits && Bare(hits.ArrayReference) is IFieldReferenceOperation { Field.Name: "perIDStaticNPCImmunity" }) return new("", $"({{ let i_ = ({E(hits.Indices[0])}) as i32 * 256; world_part(world_list::ID_NPC_IMMUNITY, i_ + ({E(hit.Indices[0])}) as i32) }} as u32)", v => throw new Unknown(o, "a change of when an NPC is hit again"));
		if (o is IFieldReferenceOperation { Field: { IsStatic: true, Name: "golemBoss" or "plantBoss" or "mechQueen" or "crimsonBoss" or "deerclopsBoss", ContainingType.Name: "NPC" } boss }) { string bn = boss.Name[..^(boss.Name == "mechQueen" ? 5 : 4)].ToUpperInvariant() + (boss.Name == "mechQueen" ? "_QUEEN" : "_BOSS"); return new("", $"(of_world(world::{bn}) as i32)", v => $"set_of_world(world::{bn}, ({v}) as f64);"); }
		if (o is IPropertyReferenceOperation { Property: { Name: "IsMechQueenUp", ContainingType.Name: "NPC" } }) return new("", "{ let q_ = of_world(world::MECH_QUEEN) as i32; q_ >= 0 && q_ < 200 && Npc(q_).is(npc::ACTIVE) && Npc(q_).whole(npc::KIND) == 127 }", v => throw new Unknown(o, "a change of it"));
		if (o is IPropertyReferenceOperation { Property: { Name: "DeadOrGhost", ContainingType.Name: "Player" }, Instance: { } gone1 }) return new("", $"{{ let p_ = {E(gone1)}; p_.is(player::DEAD) || p_.is(player::GHOST) }}", v => throw new Unknown(o, "a change of it"));
		if (o is IMemberReferenceOperation { Member: { ContainingType.Name: "NPCAimedTarget" } aimed, Instance: { } whom })
		{
			string aim = E(whom); return new("", aimed.Name switch { "Type" => "2", "Center" => $"({aim}).part(0.5, 0.5)", "Position" => $"({aim}).position()", "Velocity" => $"({aim}).velocity()", "Width" => $"({aim}).whole(player::WIDTH)", "Height" => $"({aim}).whole(player::HEIGHT)", "Size" => $"{{ let p_ = {aim}; V2(p_.whole(player::WIDTH) as f32, p_.whole(player::HEIGHT) as f32) }}",
				"Hitbox" => $"{{ let p_ = {aim}; let c_ = p_.position(); Rect(c_.0 as i32, c_.1 as i32, p_.whole(player::WIDTH), p_.whole(player::HEIGHT)) }}", "Invalid" => $"{{ let p_ = {aim}; !p_.is(player::ACTIVE) || p_.is(player::DEAD) || p_.is(player::GHOST) }}", _ => throw new Unknown(o, "this of whom it aims at") }, v => throw new Unknown(o, "a change of whom it aims at"));
		}
		if (o is IFieldReferenceOperation { Field: { IsStatic: true, Name: "zeroVector" or "unitXVector" or "unitYVector" or "unitVector", ContainingType.Name: "Vector2" } } still1) return new("", still1.Field.Name switch { "zeroVector" => "V2(0.0, 0.0)", "unitXVector" => "V2(1.0, 0.0)", "unitYVector" => "V2(0.0, 1.0)", _ => "V2(1.0, 1.0)" }, v => throw new Unknown(o, "a change of nothing"));
		if (o is IPropertyReferenceOperation { Property: { Name: "Disabled", ContainingType.Name: "ChildSafety" } }) return new("", "true", v => throw new Unknown(o, "a setting of the game"));
		if (o is IPropertyReferenceOperation { Property.Name: "Length", Instance: IFieldReferenceOperation { Field: { IsStatic: true, ContainingType: { Name: "Sets", ContainingType.Name: "TileID" or "WallID" } } } }) return new("", "4096", v => throw new Unknown(o, "the length of a list"));
		if (o is IPropertyReferenceOperation { Property.Name: "Keys" or "Values", Instance: { } dict } kv && dict.Type is INamedTypeSymbol { Name: "Dictionary" or "IDictionary" }) return new("", $"({E(dict)}).{(kv.Property.Name == "Keys" ? "keys" : "values")}()", v => throw new Unknown(o, "a change of the keys"));
		if (o is IPropertyReferenceOperation { Property.IsIndexer: true, Instance: { } many, Arguments: { Length: 1 } nth } && IsList(many.Type)) return new($"let l_ = ({E(many)}).{Id("f_AllOfIt")}(); let i_ = {E(nth[0].Value)} as i32;", "l_.at(i_)", v => $"{{ let v_ = {v}; l_.put(i_, v_); }}");
		if (HousePlace(o) is { } house) return new("", house, v => throw new Unknown(o, "another building in its place"));
		if (Bare(o) is IArrayElementReferenceOperation { Indices.Length: 1 } c && Bare(c.ArrayReference) is IFieldReferenceOperation { Field: { Name: "chest", ContainingType.Name: "Main" } }) return new("", $"Chest({E(c.Indices[0])} as i32)", v => throw new Unknown(o, "another chest in its place"));
		if (Bare(o) is IArrayElementReferenceOperation { ArrayReference: IFieldReferenceOperation { Field: { Name: "TrailingMode" or "TrailCacheLength" } set }, Indices: { Length: 1 } own } && Who is { } w && trails.TryGetValue(w, out var tail) && (Bare(own[0]) is IPropertyReferenceOperation { Property.Name: "Type" } || Bare(own[0]) is IFieldReferenceOperation { Field.Name: "type", Instance: { } its } && Bare(its) is IPropertyReferenceOperation { Property.Name: "Projectile" or "NPC" })) return new("", (set.Name == "TrailingMode" ? tail.Mode : tail.Long) + "i32", v => throw new Unknown(o, "a change of what it remembers"));
		if (Bare(o) is IArrayElementReferenceOperation { ArrayReference: IFieldReferenceOperation { Field: { Name: "TrailCacheLength" } }, Indices: { Length: 1 } whose } && Bare(whose[0]) is IMemberReferenceOperation { Member.Name: "type", Instance: { } one1 } && one1.Type.Name is "Projectile" or "NPC") return new("", $"({E(one1)}.in_list({one1.Type.Name.ToLowerInvariant()}_list::{Wide(one1.Type.Name.ToLowerInvariant() + "_list")["oldpos"].Values.First()}, i32::MIN) as i32)", v => throw new Unknown(o, "a change of vanilla's lists"));
		if (Bare(o) is IArrayElementReferenceOperation { ArrayReference: IFieldReferenceOperation { Field: { ContainingType.Name: "Main", Name: "tileSolid" or "tileSolidTop" } solids }, Indices: { Length: 1 } kind1 }) return new("", $"is_so(\"Main.{solids.Name}\", {E(kind1[0])} as i32)", v => { if (said.Add("solid")) Report.Note(Where(inside), "for the world's making it changes which tiles are solid: left as it is"); return "{ }"; });
		if (o is not IMemberReferenceOperation { Member: var m, Instance: { } on }) return null;
		if (m.ContainingType.Name == "SoundStyle" && m.Name is "Volume" or "Pitch" or "PitchVariance" or "MaxInstances" or "SoundLimitBehavior" or "IsLooped" or "PauseBehavior" or "Type")
		{
			var p = Reached(on); if (m.Name is "Volume" or "Pitch") { string at = m.Name == "Volume" ? "1" : "2"; return new(p.Pre, "(" + p.Get + ")." + at, v => $"{{ let mut p_ = {p.Get}; p_.{at} = {v}; {p.Set("p_")} }}"); }
			return new(p.Pre, m.Name == "PitchVariance" ? "0f32" : throw new Unknown(o, "this of a sound"), v => m.Name == "PitchVariance" ? $"{{ let mut p_ = {p.Get}; p_.2 += (next_float() - 0.5) * {v}; {p.Set("p_")} }}" : "{ }");
		} string n = m.Name; if (m.ContainingType is { Name: "Ref" } r && r.ContainingNamespace.Name == "Terraria" && n == "Value") return new($"let h_ = {E(on)};", "h_.get()", v => $"{{ let v_ = {v}; h_.set(v_); }}");
		if (m.ContainingType.Name == "DrawData" && m.ContainingType.ContainingNamespace.Name == "DataStructures" && n switch { "texture" => "pic", "position" => "at", "sourceRect" => "part", "color" => "color", "rotation" => "turn", "origin" => "from", "scale" => "scale", "effect" => "flip", "shader" => "", "ignorePlayerRotation" => "", _ => null } is { } dd)
		{ var p = Reached(on); return new(p.Pre, dd == "" ? n == "shader" ? "0" : "false" : dd == "flip" ? $"(({p.Get}).flip as {Type(TypeOf(m), o)})" : $"({p.Get}).{dd}", v => dd == "" ? "{ }" : $"{{ let mut p_ = {p.Get}; p_.{dd} = {v}{(dd == "flip" ? " as i32" : "")}; {p.Set("p_")} }}"); }
		if (Slot(on) is { } slot) { string cast = Type(TypeOf(m), o); Place P1(string f, string put) => new($"let s_ = {slot};", cast == "i32" ? $"s_.{f}()" : $"(s_.{f}() as {cast})", v => put == null ? throw new Unknown(o, "this of an item in a chest") : $"{{ let v_ = {v}; s_.{put}(v_ as i32); }}"); return n switch { "type" or "netID" => P1("kind", null), "stack" => P1("stack", "set_stack"), "prefix" => P1("prefix", "set_prefix"), "IsAir" => new("", $"{{ let s_ = {slot}; s_.kind() == 0 || s_.stack() <= 0 }}", v => throw new Unknown(o, "this of an item in a chest")), _ => throw new Unknown(o, $"`{n}` of an item in a chest") }; }
		if (m.ContainingType.Name == "Chest" && n is "x" or "y") return new("", $"({E(on)}).place().map_or(-1, |p_| p_.{(n == "x" ? 0 : 1)})", v => throw new Unknown(o, "the place of a chest")); return null;
	}
	/// `GenVars` after vanilla is done: what the world itself still says.
	string WorldKnown(string full, ISymbol m) => full switch
	{
		"Terraria.WorldBuilding.GenVars.structures" => "Land", "Terraria.WorldBuilding.GenBase._random" => "The", "Terraria.WorldBuilding.GenBase._worldWidth" => "(of_world(world::WIDTH) as i32)", "Terraria.WorldBuilding.GenBase._worldHeight" => "(of_world(world::HEIGHT) as i32)", "Terraria.WorldBuilding.GenVars.worldSurfaceLow" or "Terraria.WorldBuilding.GenVars.worldSurface" => "(of_world(world::SURFACE) as f64)",
		"Terraria.WorldBuilding.GenSearch.NOT_FOUND" => "NOWHERE", "Terraria.Wiring.running" => "wire_runs()", "Terraria.WorldBuilding.GenVars.dungeonX" => "(of_world(world::DUNGEON_X) as i32)", "Terraria.WorldBuilding.GenVars.dungeonSide" => "(if of_world(world::DUNGEON_X) < of_world(world::WIDTH) / 2.0 { -1 } else { 1 })",
		"Terraria.WorldBuilding.GenVars.UndergroundDesertLocation" => "desert_place()", "Terraria.WorldBuilding.GenVars.dMinX" => "dungeon_place().0", "Terraria.WorldBuilding.GenVars.dMaxX" => "{ let d_ = dungeon_place(); d_.0 + d_.2 }", "Terraria.WorldBuilding.GenVars.dMinY" => "dungeon_place().1", "Terraria.WorldBuilding.GenVars.dMaxY" => "{ let d_ = dungeon_place(); d_.1 + d_.3 }", "Terraria.WorldBuilding.GenVars.snowOriginLeft" => "snow_place().0", "Terraria.WorldBuilding.GenVars.snowOriginRight" => "{ let s_ = snow_place(); s_.0 + s_.2 }",
		"Terraria.WorldGen.beachDistance" => "380", "Terraria.WorldGen.oceanDistance" => "250", "Terraria.WorldBuilding.GenVars.tLeft" => "temple_place().0", "Terraria.WorldBuilding.GenVars.tRight" => "{ let d_ = temple_place(); d_.0 + d_.2 }", "Terraria.WorldBuilding.GenVars.tTop" => "temple_place().1", "Terraria.WorldBuilding.GenVars.tBottom" => "{ let d_ = temple_place(); d_.1 + d_.3 }",
		"Terraria.WorldBuilding.GenVars.copperBar" => "(if of_world(world::COPPER) as i32 == 7 { 20 } else { 703 })", "Terraria.WorldBuilding.GenVars.ironBar" => "(if of_world(world::IRON) as i32 == 6 { 22 } else { 704 })", "Terraria.WorldBuilding.GenVars.silverBar" => "(if of_world(world::SILVER) as i32 == 9 { 21 } else { 705 })", "Terraria.WorldBuilding.GenVars.goldBar" => "(if of_world(world::GOLD) as i32 == 8 { 19 } else { 706 })",
		"Terraria.WorldBuilding.GenVars.shimmerPosition" => "shimmer_place()", "Terraria.WorldGen.drunkWorldGen" => "(of_world(world::DRUNK_WORLD) != 0.0)", "Terraria.WorldGen.remixWorldGen" => "(of_world(world::REMIX_WORLD) != 0.0)", "Terraria.WorldGen.tenthAnniversaryWorldGen" => "(of_world(world::TENTH_ANNIVERSARY_WORLD) != 0.0)", "Terraria.WorldGen.generatingWorld" or "Terraria.WorldGen.gen" => "false", _ => null
	};
	string WorldCall(IInvocationOperation i, IMethodSymbol m, IOperation[] a)
	{
		string f = m.Name, c = m.ContainingType.Name; string A(int n) => E(a[n]); string I(int n) => $"({A(n)}) as i32"; string made = MakingOf(m.ContainingType); int k = a.Length; if (HouseCall(i, m, a) is { } house) return house; if (m.DeclaringSyntaxReferences.Length > 0) return null; string On() => AsMade(i.Instance) ?? E(i.Instance);
		if (i.Instance != null && Slot(i.Instance) is { } slot) return f switch { "SetDefaults" => $"{slot}.set_kind({A(0)})", "Prefix" => $"{slot}.set_prefix({A(0)})", "TurnToAir" => $"{slot}.set_kind(0)", _ => throw new Unknown(i, $"{f} of an item in a chest") };
		if (i.Instance?.Type is IArrayTypeSymbol { Rank: 2 }) return f switch { "GetLength" => $"({On()}).size({A(0)})", "Clone" => $"({On()}).copy()", _ => throw new Unknown(i, $"{f} of a table") };
		if (c is "TileWallWireStateData" or "Tile" && i.Instance != null) switch (f) { case "ClearEverything": return $"wipe_all({On()})"; case "ResetToType": return $"only_kind({On()}, {I(0)})"; case "ClearTile": return $"({On()}).put(tile::HAS, false)"; }
		if (c == "Mod" && f == "Call" && (i.Parent is IExpressionStatementOperation || i.Parent is IConditionalAccessOperation { Parent: IExpressionStatementOperation })) return "()";
		if (made != null) switch (made + "." + f)
			{
				case "Step.UnitApply": return $"passed_on({A(0)}, {A(1)}, {A(2)})"; case "Step.Fail": return "failed()"; case "Shape.UnitApply": return $"shaped(&({A(0)}), {A(1)}, {A(2)}, {A(3)})"; case "Step.Apply": return $"({On()}).apply({A(0)}, {A(1)}, {A(2)})"; case "Step.Output" or "Shape.Output": return $"({On()}).output({A(0)})"; case "Step.IgnoreFailures": return $"({On()}).lenient()"; case "Shape.QuitOnFail": return $"({On()}).quits({A(0)})"; case "Shape.Perform": return $"({On()}).perform({A(0)}, &({A(1)}))";
				case "When.IsValid": return $"({On()}).valid({A(0)}, {A(1)})"; case "When.Not": return $"({On()}).not()"; case "When.AreaOr": return $"({On()}).area({A(0)}, {A(1)}, false)"; case "When.AreaAnd": return $"({On()}).area({A(0)}, {A(1)}, true)"; case "Search.Conditions": return $"({On()}).when({A(0)})"; case "Search.RequireAll": return $"({On()}).every({A(0)})"; case "Search.Find": return $"({On()}).find({A(0)})";
				case "Points.Add" when k == 2: return $"({On()}).add({A(0)}, {A(1)})"; case "Points.Add" when k == 3: return $"({On()}).join(&({A(0)}), {A(1)}, {A(2)})"; case "Points.Subtract": return $"({On()}).less(&({A(0)}), {A(1)}, {A(2)})"; case "Points.Remove": return $"({On()}).remove({A(0)}, {A(1)})"; case "Points.Contains": return $"({On()}).holds({A(0)}, {A(1)})"; case "Points.Clear": return $"({On()}).clear()"; case "Points.GetBounds": return $"Points::bounds({A(0)}, &({A(1)}).all())";
				case "Land.CanPlace" when k == 2: return $"Land.free({A(0)}, None, {A(1)})"; case "Land.CanPlace" when k == 3: return $"Land.free({A(0)}, Some({A(1)}), {A(2)})"; case "Land.AddStructure": return $"{{ {A(0)}; }}"; case "Land.AddProtectedStructure": return $"Land.keep({A(0)}, {A(1)})"; default: throw new Unknown(i, $"{c}.{f}, which is not known");
			}
		string Built(string what, params string[] v) => $"build({string.Join(", ", new[] { "building::" + what }.Concat(v).Concat(Enumerable.Repeat("0", 5 - v.Length)))})"; bool Two(int n = 0) => k > n + 1 && a[n].Type.SpecialType == SpecialType.System_Int32 && a[n + 1].Type.SpecialType == SpecialType.System_Int32;
		switch (c + "." + f)
		{
			case "Actions.Chain": return $"Step::chain({A(0)})"; case "Actions.Continue": return $"Step::going_on({A(0)})"; case "Searches.Chain": return $"({A(0)}).when({A(1)})";
			case "WorldUtils.Gen" when k == 3: return $"({A(1)}).perform({A(0)}, &({A(2)}))"; case "WorldUtils.Find" when k == 3: { var p = P(a[2]); return $"{{ let at_ = ({A(1)}).find({A(0)}); {p.Pre} {p.Set("at_")} at_ != NOWHERE }}"; } case "WorldUtils.TileFrame": return $"framed({A(0)}, {A(1)}, {A(2)})"; case "WorldUtils.ClearTile": return $"clear_tile({A(0)}, {A(1)}, {A(2)})"; case "WorldUtils.ClearWall": return $"clear_wall({A(0)}, {A(1)}, {A(2)})";
			case "WorldGen.PlaceTile" when k == 7: return $"({Built("PUT", A(0), A(1), I(2), I(6), A(4) + " as i32")} != 0)"; case "WorldGen.PlaceObject" when k >= 5: return $"({Built("OBJECT", A(0), A(1), I(2), I(4), k == 8 && Value(a[7]) is not -1 ? I(7) : "0")} != 0)"; case "WorldGen.PlaceChest" when k == 5: return Built("CHEST", A(0), A(1), I(2), I(4), $"({A(3)}) as i32");
			case "WorldGen.PlacePot" when k == 4: return $"({Built("POT", A(0), A(1), I(2), I(3))} != 0)"; case "WorldGen.PlaceJunglePlant" when k >= 5: return $"{{ {Built("JUNGLE_PLANT", A(0), A(1), I(2), A(3), A(4))}; }}"; case "WorldGen.GrowTree" when k >= 2: return $"({Built("TREE", A(0), A(1))} != 0)"; case "WorldGen.GrowPalmTree" when k >= 2: return $"({Built("PALM", A(0), A(1))} != 0)"; case "WorldGen.GrowAlch" when k == 2: return $"{{ {Built("HERB", A(0), A(1))}; }}";
			case "WorldGen.SlopeTile" when k >= 3: return $"({Built("SLOPE", A(0), A(1), A(2))} != 0)"; case "WorldGen.PoundTile": return $"({Built("POUND", A(0), A(1))} != 0)"; case "Tile.SmoothSlope" when k >= 3: return $"{{ {Built("SMOOTH", A(0), A(1), I(2))}; }}"; case "WorldGen.paintTile" or "WorldGen.PaintTile" when k >= 3: return $"({Built("PAINT", A(0), A(1), I(2))} != 0)"; case "WorldGen.paintWall" when k >= 3: return $"({Built("PAINT_WALL", A(0), A(1), I(2))} != 0)";
			case "WorldGen.TileFrame" when k >= 2: return $"{{ {Built("FRAME", A(0), A(1))}; }}"; case "WorldGen.SquareWallFrame" or "Framing.WallFrame" when k >= 2: return $"{{ {Built("FRAME_WALL", A(0), A(1))}; }}"; case "WorldGen.Convert" when k >= 3 && Value(a[2]) is int and >= 0: return $"{{ {Built("CONVERT", A(0), A(1), A(2), k > 3 && a[3].Type.SpecialType == SpecialType.System_Int32 ? A(3) : "0")}; }}"; case "WorldGen.SpreadGrass" when k >= 5: return $"{{ {Built("GRASS", A(0), A(1), A(2), A(3), I(4))}; }}";
			case "WorldGen.TileRunner" when k >= 10 && !(Value(a[4]) is int and >= 0 && Value(a[5]) is false && Value(a[6]) is 0f or 0d or 0): return $"vein({A(0)}, {A(1)}, {A(2)} as f64, {A(3)}, {A(4)}, {A(5)}, {A(6)} as f64, {A(7)} as f64, {A(8)}, {A(9)})"; case "WorldGen.digTunnel" when k == 7: return $"tunnel({A(0)} as f64, {A(1)} as f64, {A(2)} as f64, {A(3)} as f64, {A(4)}, {A(5)}, {A(6)})"; case "WorldGen.RandomWorldPoint" when k == 4: return $"{{ let (t_, r_, b_, l_) = ({A(0)}, {A(1)}, {A(2)}, {A(3)}); Pt(between(l_, of_world(world::WIDTH) as i32 - r_), between(t_, of_world(world::HEIGHT) as i32 - b_)) }}";
			case "WorldGen.AddBuriedChest" when k == 7 && Two(): { if (said.Add("buried")) Report.Note(Where(inside), "a buried chest holds only what the mod names, not vanilla's other finds"); return $"buried_chest({A(0)}, {A(1)}, {I(2)}, {I(4)})"; } case "WorldGen.EmptyTileCheck" when k >= 4: return $"no_tile({A(0)}, {A(1)}, {A(2)}, {A(3)}, {(k > 4 ? A(4) : "-1")})"; case "Wiring.SkipWire" when k == 2: return $"skip_wire({A(0)}, {A(1)})"; case "ThreadPool.QueueUserWorkItem": return "{ " + DoneNow(a[0], i) + " true }"; case "Chest.FindChest": return Built("CHEST_AT", A(0), A(1)); case "WorldGen.GetWorldSize": return "(match of_world(world::WIDTH) as i32 { w_ if w_ <= 4200 => 0, w_ if w_ <= 6400 => 1, _ => 2 })";
		}
		return null;
	}
	/// Steps given as functions, and what is done on another thread: `(object _) => { … }`.
	string DoneNow(IOperation f, IOperation at)
	{
		f = Bare(f); if (f is IDelegateCreationOperation d) f = Bare(d.Target); if (f is IMethodReferenceOperation { Method: { DeclaringSyntaxReferences.Length: > 0 } m }) return Own(m, null, m.Parameters.Select(p => Type(p.Type, at) == "The" ? "The" : throw new Unknown(at, "a step that asks for " + p.Type)).ToArray(), at) + ";";
		if (f is not IAnonymousFunctionOperation l) throw new Unknown(at, "a function that is not written here"); if (l.Body.Descendants().Any(x => x is IReturnOperation { IsImplicit: false })) { string was = leave; leave = "'done_"; try { return $"'done_: {{ {string.Concat(l.Body.Operations.Select(S))} }}"; } finally { leave = was; } } return "{ " + string.Concat(l.Body.Operations.Select(S)) + " }";
	}
}
