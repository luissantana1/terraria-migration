// What a mod draws into the interface (`ModifyInterfaceLayers`), its classes of which there is one of each kind (`ModType`), and the texts it asks for by a key.
// `rt/src/drawn.rs` is what it writes for.
using System; using System.Collections.Generic; using System.IO; using System.Linq; using System.Reflection.Metadata; using System.Reflection.PortableExecutable; using System.Text; using System.Text.Json; using System.Text.RegularExpressions;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	// ---- Classes of which there is one: a number says which

	List<INamedTypeSymbol> soles; List<INamedTypeSymbol> Soles => soles ??= things.Where(Sole).ToList();
	static bool Sole(ITypeSymbol t) => t is INamedTypeSymbol { DeclaringSyntaxReferences.Length: > 0, IsGenericType: false } && Kind(t) == "ModType";
	/// Another class may have its own in the place of it, so which one it is shows only when it runs.
	static bool Free(ISymbol m) => m is { IsStatic: false } && (m.IsVirtual || m.IsAbstract || m.IsOverride) && Sole(m.ContainingType);
	static bool OnBase(IOperation on) => on?.Syntax is BaseExpressionSyntax;
	string OneOf(ITypeSymbol t, IOperation at) { t = Meant(t); int n = Soles.FindIndex(s => SymbolEqualityComparer.Default.Equals(s, t)); return n >= 0 ? $"Sole({n})" : throw new Unknown(at, "the one there is of " + t.Name); }
	/// `x is SomeClass`.
	string IsOne(string v, ITypeSymbol t) { var all = Soles.Select((s, n) => (s, n)).Where(s => Derives(s.s, (INamedTypeSymbol)Meant(t))).Select(s => s.n.ToString()).ToList(); return all.Count == 0 ? "false" : $"matches!(({v}).0, {string.Join(" | ", all)})"; }
	readonly Dictionary<IMethodSymbol, Made> chosen = new(SymbolEqualityComparer.Default);
	string OfSole(IMethodSymbol m, IOperation on, string[] args, IOperation at)
	{
		string who = on == null || Bare(on) is IInstanceReferenceOperation ? "me" : E(on); var d = Free(m) && !OnBase(on) ? Chosen(m, at) : Translate(m); if (d.Error != null) throw new Unknown(at, "it needs " + Where(m) + " (" + d.Error + ")"); now?.Needs.Add(d); return $"{d.Name}({string.Join(", ", args.Prepend(who))})";
	}
	Made Chosen(IMethodSymbol m, IOperation at)
	{
		while (m.OverriddenMethod is { DeclaringSyntaxReferences.Length: > 0 } above) m = above; if (chosen.TryGetValue(m, out var d)) return d;
		string name = "any_" + Snake(m.ContainingType.Name) + "_" + Snake(m.Name.Replace("get_", "")); while (!madeNames.Add(name)) name += "_"; d = chosen[m] = made[(m, null)] = new Made { Name = name };
		var (was, self0, concrete0, leave0) = (now, self, concrete, leave); (now, self, concrete, leave) = (d, null, null, null);
		try
		{
			if (Refused.TryGetValue(name, out string why)) throw new Unknown(null, "its Rust does not hold: " + why); string back = Type(m.ReturnType, null); var of = (m.AssociatedSymbol as IPropertySymbol)?.Name; bool puts = m.MethodKind == MethodKind.PropertySet; var arms = new StringBuilder();
			foreach (var t in Soles.Where(t => Derives(t, m.ContainingType)))
			{
				IMethodSymbol its = null; IPropertySymbol held = null;
				if (of == null) its = Own(t, m.Name, x => x.Parameters.Length == m.Parameters.Length && x.Parameters.Zip(m.Parameters).All(p => SymbolEqualityComparer.Default.Equals(p.First.Type, p.Second.Type)));
				else for (var c = t; c != null && its == null && held == null; c = c.BaseType) if (c.GetMembers(of).OfType<IPropertySymbol>().FirstOrDefault() is { } p) { if (Auto(p)) held = p; else its = puts ? p.SetMethod : p.GetMethod; }
				if (its is { IsAbstract: true } || its == null && held == null) continue; string line;
				if (held != null) { string f = Held(held, Soles.Count, at), type = Type(held.Type, at); bool store = stores.Contains(f); line = puts ? store ? $"{f}.with(|s_| s_.set(me.0, a0_))" : $"{f}.set::<{type}>(me.0, a0_)" : store ? $"{f}.with(|s_| s_.get(me.0))" : $"{f}.get::<{type}>(me.0)"; }
				else { var x = Translate(its); if (x.Error != null) { if (!m.ReturnsVoid) throw new Unknown(null, "it needs " + Where(its) + " (" + x.Error + ")"); Report.Miss(Where(its), x.Error); continue; } d.Needs.Add(x); line = $"{x.Name}({string.Join(", ", m.Parameters.Select((_, i) => $"a{i}_").Prepend("me"))})"; }
				arms.Append($"{Soles.IndexOf(t)} => {line},\n");
			}
			d.Text = $"fn {name}(me: Sole{string.Concat(m.Parameters.Select((p, i) => $", a{i}_: {(ByValue(p) ? "" : "&mut ")}{Type(p.Type, null)}"))}){(back == "()" ? "" : " -> " + back)} {{\nmatch me.0 {{\n{arms}_ => {(back == "()" ? "{}" : $"panic!(\"{Where(m)} of nothing\")")}\n}}\n}}\n";
		}
		catch (Unknown e) { d.Error = e.Message; }
		finally { (now, self, concrete, leave) = (was, self0, concrete0, leave0); }
		return d;
	}

	// ---- The layers

	/// What is asked before something is drawn says whether it is there at all: it must not be left out.
	bool drawing; static bool Leaves(IOperation o) => o is IReturnOperation || o is IConditionalOperation c && (Leaves(c.WhenTrue) || Leaves(c.WhenFalse)) || o is IBlockOperation b && b.Operations.Any(Leaves);

	/// Each layer it puts between vanilla's is a function of its own; the whole of them lies over vanilla's interface here.
	void Layers(INamedTypeSymbol t, IMethodSymbol m, HashSet<string> used)
	{
		used.Add(t.Name + "." + m.Name); int n = 0; if (Body(m) is not { } body) return;
		foreach (var o in body.Descendants().OfType<IObjectCreationOperation>().Where(o => o.Type?.Name == "LegacyGameInterfaceLayer"))
		{
			string title = o.Arguments.FirstOrDefault(a => a.Parameter.Ordinal == 0)?.Value.ConstantValue.Value as string ?? "of " + t.Name; var does = o.Arguments.First(a => a.Parameter.Ordinal == 1).Value; does = Bare(does) is IDelegateCreationOperation c ? c.Target : Bare(does);
			var d = new Made { Name = "layer_" + Snake(title) }; while (!madeNames.Add(d.Name)) d.Name += "_"; var (was, at, leave0) = (now, inside, leave); now = d; leave = null; drawing = true;
			try
			{
				if (Refused.TryGetValue(d.Name, out string why)) throw new Unknown(null, "its Rust does not hold: " + why); if (does is not IAnonymousFunctionOperation f) throw new Unknown(o, "a layer that is a method");
				inside = f.Symbol; made[(f.Symbol, t)] = d; d.Text = $"fn {d.Name}() -> bool {Block(f.Body)[..^1]}#[allow(unreachable_code)]\n{{ true }}\n}}\n"; if (!Good(d)) throw new Unknown(null, "it needs something that could not be translated");
				int scale = o.Arguments.FirstOrDefault(a => a.Parameter.Ordinal == 2) is { } s && Value(s.Value) is { } v ? Convert.ToInt32(v) : 0; draws.Add($"in_layer({scale}, {d.Name});"); Report.Did("layers of the interface"); n++;
			}
			catch (Unknown e) { d.Error = e.Message; Report.Miss($"{Where(m)}, \"{title}\"", e.Message); }
			finally { (now, inside, leave) = (was, at, leave0); drawing = false; }
		}
		if (n > 0) Report.Note(Where(m), "its layers lie over all of vanilla's interface, under the text at the pointer");
	}

	// ---- Pictures

	readonly Dictionary<string, string> shown = new();
	/// The game knows no name of more than 64 letters: of a longer one stand its beginning and a number made of all of it.
	static string Short(string name) => name.Length <= 64 ? name : name[..54] + "_" + Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(System.Text.Encoding.UTF8.GetBytes(name)))[..9].ToLowerInvariant();
	/// `ModContent.Request<Texture2D>("Mod/Some/Path")`: its name here and its size.
	string PictureOf(string path, IOperation at)
	{
		if (shown.TryGetValue(path, out string known)) return known; string own = path.StartsWith(Mod.Name + "/") ? path[(Mod.Name.Length + 1)..] : throw new Unknown(at, "a picture that is not the mod's"); int w, h; byte[] b;
		string name = Short("drawn_" + Snake(own.Replace('/', '_'))), made = Path.Combine(to, "Images", name + ".png"); Directory.CreateDirectory(Path.Combine(to, "Images"));
		if (Mod.Files.TryGetValue(own + ".rawimg", out b)) { (w, h, b) = Media.Raw(b, multiplied); if (!File.Exists(made)) Press(made, w, h, b); } else if (Mod.Files.TryGetValue(own + ".png", out b)) { (w, h) = Media.Size(b); File.WriteAllBytes(made, b); } else throw new Unknown(at, "a picture that is not in the mod");
		Report.Did("pictures"); return shown[path] = $"Pic(\"{name}\", {w}, {h})";
	}
	/// Only the letters of the usual size are known.
	void Letters(IOperation font) { if (!Regex.IsMatch(font.Syntax.ToString(), @"\bMouseText\b")) throw new Unknown(font, "letters of another size"); }

	// ---- Values, places and calls

	static readonly HashSet<string> Alone1 = new() { "SpriteBatch", "KeyboardState", "DifficultySliderPower", "ASharedSliderPower", "CreativePowerManager" };
	string DrawnType(ITypeSymbol t, IOperation at)
	{
		if (Sole(t)) return "Sole"; string space = t.ContainingNamespace?.ToDisplayString() ?? "";
		if (t.Name == "Texture2D" || t is INamedTypeSymbol { Name: "Asset", TypeArguments: { Length: 1 } of } && of[0].Name == "Texture2D") return "Pic"; if (t.Name == "LocalizedText" && space == "Terraria.Localization") return "Str"; if (t.Name == "StringBuilder" && space == "System.Text") return "Build";
		if (Alone1.Contains(t.Name) && (space.StartsWith("Terraria") || space.StartsWith("Microsoft.Xna"))) return "The";
		if (t is INamedTypeSymbol { TypeKind: TypeKind.Delegate, IsGenericType: false, DeclaringSyntaxReferences.Length: > 0, DelegateInvokeMethod: { } call } && call.Parameters.All(ByValue)) return $"Call<{Pointer(call, at)}>"; return null;
	}
	string Pointer(IMethodSymbol m, IOperation at) => $"fn({string.Join(", ", m.Parameters.Select(p => Type(p.Type, at)))}){(m.ReturnsVoid ? "" : " -> " + Type(m.ReturnType, at))}";
	IOperation asFunction;
	/// Within a function that is only kept as a value: it runs after the variable it may ask for has begun.
	bool later;
	static bool Journeys(ISymbol m) => m.Name == "_sliderCurrentValueCache";
	/// What is given for the places of a text, as one list.
	string Given(IOperation[] a, IOperation at)
	{
		if (a.Length == 1 && a[0].Type is IArrayTypeSymbol) return E(Bare(a[0])); return $"List::<Str>::of(vec![{string.Join(", ", a.Select(x => $"cat(&[&({E(Unboxed(x))})])"))}])";
	}
	/// null: nothing of this kind.
	string DrawnValue(IOperation o)
	{
		switch (o)
		{
			case IPropertyReferenceOperation { Property: var p, Instance: { } on } when Free(p) && !OnBase(on): return OfSole(p.GetMethod, on, Array.Empty<string>(), o);
			case IArrayCreationOperation { Type: IArrayTypeSymbol { ElementType.SpecialType: SpecialType.System_Object }, Initializer: { } all }: return Given(all.ElementValues.ToArray(), o);
			case IDelegateCreationOperation { Type: { } t } d when DrawnType(t, o) is { } fn && fn.StartsWith("Call<") && Bare(d.Target) is not IMethodReferenceOperation { Method: { IsStatic: true, DeclaringSyntaxReferences.Length: > 0 } }: throw new Unknown(o, "a function that is written in its place as a value");
			case IMethodReferenceOperation { Parent: IDelegateCreationOperation { Type: { } t } } f when f != asFunction && DrawnType(t, o) is { } fn && fn.StartsWith("Call<"): bool later0 = later; asFunction = f; later = true; try { return $"Call(Some(({E(f)}) as {fn[5..^1]}))"; } finally { asFunction = null; later = later0; }
			case IIsTypeOperation { ValueOperand: { Type: { } kin } v1 } i1 when Related(kin, Meant(i1.TypeOperand)): return IsIt($"({E(v1)})", (INamedTypeSymbol)Meant(i1.TypeOperand)); case IIsTypeOperation { ValueOperand: { Type: { } from } v } i when Sole(from) && Sole(i.TypeOperand): return IsOne(E(v), i.TypeOperand);
			case IArrayElementReferenceOperation { Indices.Length: 1, ArrayReference: IFieldReferenceOperation { Field: { ContainingType.Name: "TextureAssets", Name: "Projectile" or "Npc" or "Item" } f1 } } tex: return $"{Pictures(f1.Name)}.with(|p_| p_.get(&({E(tex.Indices[0])} as i32)).copied().unwrap_or(Pic(\"\", 0, 0)))";
			case IMemberReferenceOperation r: return DrawnMember(r);
		}
		return null;
	}
	string DrawnMember(IMemberReferenceOperation r)
	{
		var m = r.Member; string of = m.ContainingType.Name, n = m.Name, space = m.ContainingNamespace?.ToDisplayString() ?? ""; if (m.DeclaringSyntaxReferences.Length > 0) return null; string On() => E(r.Instance);
		if (of == "Main" && n == "screenPosition") return "corner()"; if (Journeys(m)) return "journey_slider()"; if (n == "IsAir" && r.Instance is IFieldReferenceOperation { Field: { Name: "mouseItem", ContainingType.Name: "Main" } }) return $"is_air(Item::of({Me()}, 58))";
		if (n == "Count" && r.Instance is { } counted && Bare(counted) is IInvocationOperation { TargetMethod: { Name: "Matches", ContainingType.Name: "Regex", IsStatic: true } } find && find.Arguments.Length == 2 && find.Arguments[1].Value.ConstantValue.Value is string what && Regex.Escape(what.Replace("\n", "")) == what.Replace("\n", "")) return $"count_in(&{E(find.Arguments[0].Value)}, {Table.Text(what)})";
		if (of == "Asset" && n == "Value" && Type(r.Type, r) == "Pic") return On(); if (of == "Asset" && n == "IsLoaded") return "true"; if (of == "Texture2D" && n is "Width" or "Height") return $"({On()}).{(n == "Width" ? 1 : 2)}"; if (of == "LocalizedText") return n switch { "Empty" => "Str::of(\"\")", "Value" => On(), _ => null };
		if (of == "GameModeData" && n is "IsMasterMode" or "IsExpertMode") return $"(of_world(world::GAME_MODE) == {(n == "IsMasterMode" ? "2.0" : "1.0")})"; if (of == "CreativePowerManager" && n == "Instance") return "The";
		// As long as the lists of `Register…Set`.
		if (n == "Count" && of switch { "TileID" => 754, "WallID" => 367, "ItemID" => 6196, "ProjectileID" => 1136, "NPCID" => 697, "BuffID" => 401, _ => 0 } is > 0 and var kinds) return $"({kinds} as {Type(r.Type, r)})"; // What is of vanilla in the port; what is of mods comes after.
		if (of.EndsWith("Loader") && n.EndsWith("Count") && r.Parent is IArrayCreationOperation) return of == "TileLoader" ? "4096" : "16384"; // Tables of tiles by tiles have to fit in the memory of a mod.
		if (of == "PlayerInput" && n == "CurrentInputMode") return "0"; if (of != "Main" || space != "Terraria" || !m.IsStatic) return null;
		return n switch { "spriteBatch" or "keyState" => "The", "ThickMouse" => "false", "mouseLeft" => "held_button(false)", "mouseRight" => "held_button(true)", "screenWidth" => "screen().0", "screenHeight" => "screen().1", "mouseX" => "pointer().0", "mouseY" => "pointer().1", "MouseScreen" => "pointer().v2()", "mouseLeftRelease" => "fresh_button(false)", "mouseRightRelease" => "fresh_button(true)", _ => null };
	}
	Place DrawnPlace(IOperation o)
	{
		if (o is IPropertyReferenceOperation { Property: var p, Instance: { } on } && Free(p) && !OnBase(on)) return new("", OfSole(p.GetMethod, on, Array.Empty<string>(), o), v => p.SetMethod == null ? throw new Unknown(o, "a change of what is only read") : OfSole(p.SetMethod, on, new[] { v }, o) + ";");
		if (o is IPropertyReferenceOperation { Property: { Name: "GameMode", IsStatic: true, ContainingType.Name: "Main" } }) return new("", "(of_world(world::GAME_MODE) as i32)", v => $"{{ let v_ = {v}; set_of_world(world::GAME_MODE, v_ as f64); }}");
		if (o is IFieldReferenceOperation { Field: { Name: "mouseInterface", ContainingType.Name: "Player" }, Instance: { } who }) return new($"let e_ = {E(who)};", "e_.is(player::MOUSE_INTERFACE)", v => $"over_interface(e_, {v});"); return null;
	}
	/// `GameShaders.Misc["…"]` of a shader that makes a round shield of what is drawn: the port has one like it (`shield`). The others are not known.
	static bool Shield(IInvocationOperation i)
	{
		var on = Bare(i.Instance); while (on is IInvocationOperation more && more.Instance != null) on = Bare(more.Instance);
		return on is IPropertyReferenceOperation { Property.IsIndexer: true, Arguments: { Length: 1 } n } && n[0].Value.ConstantValue is { HasValue: true, Value: "CalamityMod:SupremeShield" };
	}
	string DrawnCall(IInvocationOperation i)
	{
		var m = i.TargetMethod.ReducedFrom ?? i.TargetMethod; var given = i.Arguments.Where(x => x.Parameter != null).GroupBy(x => x.Parameter.Name).ToDictionary(x => x.Key, x => x.First().Value); var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToArray(); string f = m.Name, c = m.ContainingType.Name; string A(int n) => E(a[n]); string On() => E(i.Instance);
		if (i.TargetMethod.MethodKind == MethodKind.DelegateInvoke && i.Instance?.Type is { } dt && DrawnType(dt, i) is { } fn && fn.StartsWith("Call<")) return $"({On()}).it()({string.Join(", ", a.Select(E))})";
		if (f == "GetInstance" && c == "ModContent" && Sole(Meant(m.TypeArguments.Length == 1 ? i.TargetMethod.TypeArguments[0] : m.ContainingType))) return OneOf(i.TargetMethod.TypeArguments[0], i);
		if (f == "GetValueOrDefault" && i.Instance?.Type?.OriginalDefinition.SpecialType == SpecialType.System_Nullable_T) return a.Length == 0 ? $"({On()}).unwrap_or_default()" : $"({On()}).unwrap_or({A(0)})"; if (c == "CalamityUtils" && f == "ExitShaderRegion") return "shield(false)";
		if (c == "MiscShaderData" && Shield(i)) { string before = Bare(i.Instance) is IInvocationOperation chained ? E(chained) + "; " : ""; if (f is "UseColor" or "UseSecondaryColor" && a.Length == 1) return $"{{ {before}shield_color({(f == "UseColor" ? 0 : 1)}, {A(0)}); }}"; if (f == "Apply") return $"{{ {before}shield(true); }}"; if (f.StartsWith("Use") || f == "SetShaderTexture") return $"{{ {before}}}"; }
		if (m.DeclaringSyntaxReferences.Length > 0) return null;
		IOperation Of(string name) => given.GetValueOrDefault(name);
		switch (c + "." + f)
		{
			case "DrawData.Draw": return $"({On()}).draw()"; case "ArmorShaderDataSet.Apply" or "HairShaderDataSet.Apply": if (Value(a[0]) is null or not 0) if (!said.Contains("dyes")) { said.Add("dyes"); Report.Note("drawing", "the colors of a dye are not on what a mod draws itself"); } return "()";
			case "SpriteBatch.End": return "shield(false)"; case "SpriteBatch.Begin": if (Of("effect") is { } fx && !(fx.ConstantValue is { HasValue: true, Value: null })) throw new Unknown(i, "drawing with a shader"); return $"add_up({(Of("blendState") is { } blend && Bare(blend) is IMemberReferenceOperation { Member.Name: "Additive" } ? "true" : "false")})";
			case "SpriteBatch.Draw" or "Main.EntitySpriteDraw":
			{
				string pic = E(Of("texture")), color = E(Of("color")), turn = Of("rotation") is { } r ? E(r) : "0.0", from = Of("origin") is { } g ? E(g) : "V2(0.0, 0.0)", flip = Of("effects") is { } ef ? E(ef) + " as i32" : "0"; string part = Of("sourceRectangle") is not { } s ? "None" : E(s);
				if (Of("destinationRectangle") is { } into) return $"sprite_in({pic}, {E(into)}, {part}, {color}, {turn}, {from}, {flip})"; string scale = Of("scale") is not { } z ? "V2(1.0, 1.0)" : z.Type.Name == "Vector2" ? E(z) : $"{{ let v_ = {E(z)}; V2(v_, v_) }}"; return $"sprite_at({pic}, {E(Of("position"))}, {part}, {color}, {turn}, {from}, {scale}, {flip})";
			}
			case "Projectile.GetAlpha" or "NPC.GetAlpha":
			{
				bool shot = c == "Projectile"; string plain = $"{{ let (e_, c_) = ({On()}, {A(0)}); seen_through(c_, e_.whole({(shot ? "projectile" : "npc")}::ALPHA)) }}"; if ((self ?? inside?.ContainingType) is not { } who || Kind(who) != (shot ? "ModProjectile" : "ModNPC") || Bare(i.Instance) is not IMemberReferenceOperation { Instance: { } its1 } || Bare(its1) is not IInstanceReferenceOperation || Own(who, "GetAlpha") is not { IsOverride: true } ga) return plain;
				return $"{{ let c0_ = {A(0)}; {Own(ga, null, new[] { "c0_" }, i)}.unwrap_or(seen_through(c0_, me.whole({(shot ? "projectile" : "npc")}::ALPHA))) }}";
			}
			case "Utils.DrawInvBG": return a[1].Type.Name == "Rectangle" ? $"box_at({A(1)}, {Colored(a[2])})" : $"box_at(Rect({A(1)}, {A(2)}, {A(3)}, {A(4)}), {Colored(a[5])})"; case "Main.MouseText": return $"mouse_text(&{A(0)})";
			case "ChatManager.GetStringSize": Letters(a[0]); return $"(text_size(&{A(1)}) * {A(2)})"; case "DynamicSpriteFont.MeasureString": Letters(i.Instance); return $"text_size(&{A(0)})"; case "DynamicSpriteFontExtensionMethods.MeasureString": Letters(a[0]); return $"text_size(&{A(1)})";
			case "ChatManager.DrawColorCodedStringWithShadow" when a[2].Type.SpecialType == SpecialType.System_String && Of("baseColor") is { } bc && Of("baseScale") is { } bs: Letters(a[1]); return $"{{ text_at(&{A(2)}, {E(Of("position"))}, {E(bc)}, {E(Of("origin"))}, ({E(bs)}).0); V2(0.0, 0.0) }}";
			case "Utils.DrawBorderString": return $"{{ let (t_, p_, c_, z_) = ({A(1)}, {A(2)}, {A(3)}, {A(4)}); let s_ = text_size(&t_) * z_; text_at(&t_, p_ - V2(s_.0 * {A(5)}, s_.1 * {A(6)}), c_, V2(0.0, 0.0), z_); s_ }}"; case "Utils.DrawBorderStringFourWay": Letters(a[1]); return $"text_at(&{A(2)}, V2({A(3)}, {A(4)}), {A(5)}, {A(7)}, {A(8)})";
			case "Utils.Size" when Type(a[0].Type, i) == "Pic": return $"({A(0)}).size()"; case "Utils.Frame" when Type(a[0].Type, i) == "Pic" && a.Length == 7: return $"({A(0)}).frame({string.Join(", ", a.Skip(1).Select(E))})"; case "Utils.Hex3": return $"({A(0)}).hex()"; case "Utils.PressingShift": return "(of_world(world::SHIFT) != 0.0)";
			case "ModContent.Request" when i.TargetMethod.TypeArguments[0].Name == "Texture2D" && PathIn(a[0]) is { } path: return PictureOf(path, i);
			case "Language.GetText" or "Language.GetOrRegister" when a[0].Type.SpecialType == SpecialType.System_String: Texts(); return $"told(TEXTS, &{A(0)}, &[])"; case "LocalizedText.Format" or "LocalizedText.WithFormatArgs": return $"filled(&{On()}, {Given(a, i)})"; case "LocalizedText.ToString": return On();
			case "Language.GetTextValue" when a.Length == 2 && a[1].Type is IArrayTypeSymbol && Bare(a[1]) is not IArrayCreationOperation: Texts(); return $"filled(&told(TEXTS, &{A(0)}, &[]), {A(1)})"; case "ModKeybind.GetAssignedKeys" or "ModKeybind.GetAssignedKeysOrEmpty": return $"({On()}).assigned()"; case "CreativePowerManager.GetPower": return "The"; case "APerPlayerTogglePower.GetIsUnlocked" or "ICreativePower.GetIsUnlocked" or "ASharedSliderPower.GetIsUnlocked" or "DifficultySliderPower.GetIsUnlocked": return "true";
			case "StringBuilder.Append" when a.Length == 1: return $"({On()}).add(&({E(Unboxed(a[0]))}))"; case "StringBuilder.AppendLine": return $"({On()}).add(&Str::of(\"\")){(a.Length == 1 ? $".add(&({E(Unboxed(a[0]))}))" : "")}.add(&'\\n')"; case "StringBuilder.ToString" when a.Length == 0: return $"({On()}).text()";
			case "Enumerable.Repeat": return $"{{ let v_ = {A(0)}; List::sized({A(1)}, v_) }}"; case "Enumerable.Append": return $"{{ let l_ = ({A(0)}).copy(); l_.add({A(1)}); l_ }}"; case "Enumerable.SingleOrDefault" when a.Length == 2: return $"({A(0)}).find({A(1)}, <{Type(i.Type, i)}>::default())"; case "String.Concat" when a.Length == 1 && Head(Type(Bare(a[0]).Type, i)) == "List": return $"Str::join(Str::of(\"\"), {E(Bare(a[0]))})";
		}
		return null;
	}
	string Colored(IOperation c) => Bare(c) is IDefaultValueOperation || c is IDefaultValueOperation ? "(Rgb(63, 65, 151, 255) * 0.785)" : E(c);

	// ---- Texts by a key

	/// Where tModLoader is: vanilla's English texts are in it.
	public static string Library; Dictionary<string, string> vanillas;
	Dictionary<string, string> Vanillas()
	{
		if (vanillas != null) return vanillas; vanillas = new(); if (Library == null) return vanillas;
		using var pe = new PEReader(File.OpenRead(Library)); var md = pe.GetMetadataReader(); if (pe.PEHeaders.CorHeader.ResourcesDirectory is not { Size: > 0 } where) return vanillas; var all = pe.GetSectionData(where.RelativeVirtualAddress);
		foreach (var h in md.ManifestResources)
		{
			var r = md.GetManifestResource(h); string n = md.GetString(r.Name); if (!r.Implementation.IsNil || !n.Contains("en_US") || !n.EndsWith(".json")) continue; var b = all.GetReader(); b.Offset = (int)r.Offset; int size = b.ReadInt32();
			try { using var j = JsonDocument.Parse(Encoding.UTF8.GetString(b.ReadBytes(size)).TrimStart('\uFEFF'), new JsonDocumentOptions { AllowTrailingCommas = true, CommentHandling = JsonCommentHandling.Skip }); foreach (var s in j.RootElement.EnumerateObject()) if (s.Value.ValueKind == JsonValueKind.Object) foreach (var t in s.Value.EnumerateObject()) if (t.Value.ValueKind == JsonValueKind.String) vanillas[s.Name + "." + t.Name] = t.Value.GetString(); }
			catch (JsonException e) { Report.Note(n, "vanilla's texts could not be read: " + e.Message); }
		}
		return vanillas;
	}
	/// The texts code shows by a key that is only known when it runs: those of the mod, and those of vanilla whose keys stand in the code.
	void Texts()
	{
		if (statics.ContainsKey("TEXTS")) return; string of = "Mods." + Mod.Name + "."; var all = new SortedDictionary<string, string>(StringComparer.Ordinal) { ["Announcement.HasAwoken"] = "{0} has awoken!", ["Announcement.HasBeenDefeated_Single"] = "{0} has been defeated!", ["Announcement.HasBeenDefeated_Plural"] = "{0} have been defeated!" }; string Whole1(string v, int deep = 0) => deep > 3 ? v : Regex.Replace(v, @"\{\$([\w.]+)\}", m => (texts.TryGetValue(m.Groups[1].Value, out string t) || Vanillas().TryGetValue(m.Groups[1].Value, out t)) ? Whole1(t, deep + 1) : m.Value);
		foreach (var t in texts) if (t.Key.StartsWith(of) && (every || t.Key[of.Length..].Split('.')[0] is not ("Items" or "Tiles" or "Projectiles" or "Buffs" or "Configs" or "Bestiary" or "NPCs" or "Vanilla" or "Keybinds" or "RecipeGroup")) && t.Value.Length < 2000) all[t.Key] = Media.Shown(Whole1(t.Value)); else if (t.Key.StartsWith(of + "NPCs.") && !t.Key.EndsWith(".DisplayName") && t.Value.Length < 2000) all[t.Key] = Media.Shown(Whole1(t.Value));
		foreach (string key in C.SyntaxTrees.SelectMany(t => t.GetRoot().DescendantTokens()).Where(t => t.Value is string).Select(t => (string)t.Value).Distinct()) if (key.Contains('.') && !all.ContainsKey(key) && Vanillas().TryGetValue(key, out string said)) all[key] = Whole1(said);
		statics["TEXTS"] = "static TEXTS: &[(&str, &str)] = &[" + string.Join(", ", all.Select(t => $"({Table.Text(t.Key)}, {Table.Text(t.Value)})")) + "];";
	}
}
