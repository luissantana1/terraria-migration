// What of the game is reached by its own name: every plain value, list and small getter of projectiles, NPCs, players, dust and `Main` that the port's mods can ask
// for (its `fields/*.rs` say which), `ref` variables, the item a class of an item is about, and what is only decoration: where that is not known, it alone is left out.
using System; using System.Collections.Generic; using System.Globalization; using System.IO; using System.Linq; using System.Text.RegularExpressions;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	/// By file: C#'s name in small letters -> the numbers of its parts ("" for a plain one, x and y of a place).
	static readonly Dictionary<string, Dictionary<string, Dictionary<string, string>>> wide = new();
	/// Values that vanilla works out when asked: they cannot be set.
	static readonly HashSet<Dictionary<string, string>> asked = new();
	static Dictionary<string, Dictionary<string, string>> Wide(string file)
	{
		if (wide.TryGetValue(file, out var all)) return all; all = wide[file] = new(); string path = Path.Combine(AppContext.BaseDirectory, "..", "..", "rust", "mods", "api", "src", "fields", file + ".rs"); if (!File.Exists(path)) return all;
		foreach (Match m in Regex.Matches(File.ReadAllText(path), @"pub const (\w+): i32 = \d+; // (?:(\w+):)?(?:r#)?(get_)?(\w+?)(\(\))?(?:\.(\w+))?$", RegexOptions.Multiline))
		{
			string n = (m.Groups[2].Value is "" or "npc" ? "" : m.Groups[2].Value) + (m.Groups[5].Success ? "" : m.Groups[3].Value) + m.Groups[4].Value; n = n.Replace("_", ""); if (!all.TryGetValue(n, out var parts)) all[n] = parts = new(); if (parts.TryAdd(m.Groups[6].Value, m.Groups[1].Value) && m.Groups[5].Success) asked.Add(parts);
		}
		return all;
	}
	/// `ask` and `tell` say how one number is read and written.
	Place Numbered(string pre, Dictionary<string, string> parts, ITypeSymbol t, IOperation at, Func<string, string> ask, Func<string, string, string> tell)
	{
		if (asked.Contains(parts)) tell = (_, _) => throw new Unknown(at, "a value that cannot be changed");
		string rust = Type(t, at); string One(string n, string to) => to switch { "bool" => $"({ask(n)} != 0.0)", "f64" => ask(n), "Rgb" => $"Rgb::packed({ask(n)})", _ => $"({ask(n)} as {to})" }; string F(string n) => $"({ask(n)} as f32)";
		if (parts.TryGetValue("", out string plain)) return rust is "bool" or "f64" or "Rgb" or "f32" or "i32" or "u8" or "i16" or "u16" or "u32" or "i8" or "i64" ? new(pre, One(plain, rust), v => $"{{ let v_ = {v}; {tell(plain, rust switch { "bool" => "v_ as i32 as f64", "Rgb" => "v_.pack()", _ => "v_ as f64" })} }}") : null;
		if (rust == "V2" && parts.TryGetValue("x", out string x) && parts.TryGetValue("y", out string y)) return new(pre, $"V2({F(x)}, {F(y)})", v => $"{{ let v_ = {v}; {tell(x, "v_.0 as f64")} {tell(y, "v_.1 as f64")} }}");
		if (rust == "Rect" && parts.Count == 4) { string[] n = { parts["x"], parts["y"], parts["width"], parts["height"] }; return new(pre, "Rect(" + string.Join(", ", n.Select(k => One(k, "i32"))) + ")", v => $"{{ let v_ = {v}; {string.Concat(n.Select((k, i) => tell(k, $"v_.{i} as f64") + " "))}}}"); }
		return null;
	}
	/// A value of a thing by its name; null: the port has none.
	Place WideOf(string what, IOperation on, string name, ITypeSymbol t, IOperation at)
	{
		string m = what.ToLowerInvariant(); if (what == "Item" || !Wide(m).TryGetValue(name.ToLowerInvariant(), out var parts)) return null; if (t.Name == "DefenseStat") t = C.GetSpecialType(SpecialType.System_Int32);
		return Numbered($"let e_ = {E(on)};", parts, t, at, n => $"e_.exact({m}::{n})", (n, v) => $"e_.tell({m}::{n}, {v});");
	}
	Place WideWorld(ISymbol s, ITypeSymbol t, IOperation at) => s.IsStatic && (s.ContainingType.Name == "SavedOreTiers" ? "ORE_" + s.Name.ToUpperInvariant() : s.ContainingType.Name == "NPC" ? s.Name switch { "LunarApocalypseIsUp" => "LUNAR_APOCALYPSE_IS_UP", "waveNumber" => "WAVE_NUMBER", _ => null } : null) is { } own && s.ContainingNamespace?.ToDisplayString() == "Terraria" && s.DeclaringSyntaxReferences.Length == 0 ? new("", s is IFieldSymbol { Type.SpecialType: SpecialType.System_Boolean } or IPropertySymbol { Type.SpecialType: SpecialType.System_Boolean } ? $"(of_world(world::{own}) != 0.0)" : $"(of_world(world::{own}) as i32)", v => throw new Unknown(at, "a change of what the world is")) : s.IsStatic && (s.ContainingType.Name, s.Name) is ("DD2Event", "Ongoing") or ("Sandstorm", "Happening") ? new("", $"(of_world(world::{(s.Name == "Ongoing" ? "DD2_EVENT_ONGOING" : "SANDSTORM_HAPPENING")}) != 0.0)", v => throw new Unknown(at, "a change of an event")) : s.IsStatic && (s.ContainingType.Name == "Main" || s.ContainingType.Name == "NPC" && s.Name.StartsWith("downed")) && s.ContainingNamespace.ToDisplayString() == "Terraria" && Wide("world").TryGetValue(s.Name.ToLowerInvariant(), out var parts)
		? Numbered("", parts, t, at, n => $"exact_of_world(world::{n})", (n, v) => $"set_of_world(world::{n}, {v});") : null;
	/// `player.ownedProjectileCounts[n]`, `Main.projFrames[n]`.
	Place WidePart(IArrayElementReferenceOperation a)
	{
		if (a.Indices.Length != 1 || Bare(a.ArrayReference) is not IMemberReferenceOperation r) return null; var c = r.Member.ContainingType; if (c.ContainingNamespace?.ToDisplayString() != "Terraria") return null; bool main = c.Name == "Main" && r.Member.IsStatic; string m = c.Name.ToLowerInvariant();
		if (!main && !(c.Name is "Projectile" or "NPC" or "Player" && r.Instance != null) || !Wide((main ? "world" : m) + "_list").TryGetValue(r.Member.Name.ToLowerInvariant(), out var parts)) return null;
		return main ? Numbered($"let i_ = {E(a.Indices[0])} as i32;", parts, a.Type, a, n => $"world_part(world_list::{n}, i_)", (n, v) => throw new Unknown(a, "a change of vanilla's list")) : Numbered($"let e_ = {E(r.Instance)}; let i_ = {E(a.Indices[0])} as i32;", parts, a.Type, a, n => $"e_.in_list({m}_list::{n}, i_)", (n, v) => $"e_.set_in_list({m}_list::{n}, i_, {v});");
	}
	/// `Projectile.oldPos` as a list of its own.
	string WideList(IMemberReferenceOperation r)
	{
		if (r.Type is not IArrayTypeSymbol t || r.Instance == null || r.Member.ContainingType is not { Name: "Projectile" or "NPC" or "Player" } c || c.ContainingNamespace.ToDisplayString() != "Terraria") return null; string m = c.Name.ToLowerInvariant(); if (!Wide(m + "_list").TryGetValue(r.Member.Name.ToLowerInvariant(), out var parts)) return null;
		var one = Numbered("", parts, t.ElementType, r, n => $"e_.in_list({m}_list::{n}, i_)", (n, v) => ""); return one == null ? null : $"{{ let e_ = {E(r.Instance)}; List::of((0..{WideLength(r).Replace("(" + E(r.Instance) + ".in_list(", "(e_.in_list(")}).map(|i_| {one.Get}).collect()) }}";
	}
	string WideLength(IOperation list)
	{
		if (Bare(list) is not IMemberReferenceOperation { Instance: { } on } r || r.Member.ContainingType is not { Name: "Projectile" or "NPC" or "Player" } c) return null; string m = c.Name.ToLowerInvariant(); if (r.Member.Name is "ai" or "localAI") return m == "npc" ? "4" : "3";
		return Wide(m + "_list").TryGetValue(r.Member.Name.ToLowerInvariant(), out var parts) ? $"({E(on)}.in_list({m}_list::{parts.Values.First()}, i32::MIN) as i32)" : null;
	}

	// ---- `ref` variables

	/// They stand for a place: `ref float time = ref NPC.ai[1]`.
	readonly Dictionary<ILocalSymbol, Place> refs = new(SymbolEqualityComparer.Default); int places;
	/// The names a place looks its parts up by, so that they last longer than one statement.
	(string Pre, Place Place) Lasting(Place p)
	{
		string n = (++places).ToString(); string R(string s) => Regex.Replace(s, @"\b(e_|i_|l_|slot_)(?!\w)", m => m.Value.TrimEnd('_') + n + "_"); return (R(p.Pre), new("", R(p.Get), v => R(p.Set("\u0001")).Replace("\u0001", v)));
	}
	string RefVariable(ILocalSymbol l, IOperation first) { var (pre, place) = Lasting(P(first)); refs[l] = place; return pre + "\n"; }
	/// `public ref float Time => ref Projectile.ai[0];`: what it stands for.
	IOperation Behind(IPropertyReferenceOperation p) => p.Property is { ReturnsByRef: true, GetMethod: { } g } && Bare(p.Instance ?? p) is IInstanceReferenceOperation && (Body(g) as IBlockOperation)?.Operations is { Length: 1 } b && b[0] is IReturnOperation { ReturnedValue: { } v } ? v : null;

	// ---- The item of a class of items

	string ItemHere(IMemberReferenceOperation r) => r.Member is IPropertySymbol { Name: "Item", ContainingType.Name: "ModItem" } && Bare(r.Instance ?? r) is IInstanceReferenceOperation ? "this_item()" : null;

	// ---- Kinds of damage

	static readonly Dictionary<string, string> Classes = new() { ["GenericDamageClass"] = "Generic", ["MeleeDamageClass"] = "Melee", ["MeleeNoSpeedDamageClass"] = "Melee", ["RangedDamageClass"] = "Ranged", ["MagicDamageClass"] = "Magic", ["SummonDamageClass"] = "Summon", ["SummonMeleeSpeedDamageClass"] = "Summon", ["ThrowingDamageClass"] = "Throwing", ["DefaultDamageClass"] = "Default" };
	string ClassOf(IInvocationOperation g)
	{
		if (g.TargetMethod.TypeArguments.Length == 1) { var of = Meant(g.TargetMethod.TypeArguments[0]); return Classes.TryGetValue(of.Name, out string v) ? v : Kind(of) == "DamageClass" ? Key(of) : null; }
		return g.Arguments.Length == 1 ? (Value(g.Arguments[0].Value) as Named)?.Key : null;
	}
	Place OfClass(IInvocationOperation g)
	{
		string of = ClassOf(g), get = g.TargetMethod.Name.Replace("GetTotal", "Get"), m = get switch { "GetDamage" => "DAMAGE", "GetCritChance" => "CRIT", "GetAttackSpeed" => "SPEED", "GetArmorPenetration" => "ARMOR", _ => throw new Unknown(g, "this value of a player") }; if (of == null) throw new Unknown(g, "this kind of damage"); string pre = $"let e_ = {E(g.Instance)};";
		string cast = m == "CRIT" ? " as f32" : "", x = (m, of) switch { ("ARMOR", _) => "ARMOR_PENETRATION", ("SPEED", "Melee" or "Generic") => "MELEE_SPEED", ("DAMAGE", "Summon") => "MINION_DAMAGE", ("DAMAGE" or "CRIT", "Melee" or "Ranged" or "Magic") => of.ToUpperInvariant() + "_" + m, _ => null };
		if (m == "ARMOR" && of != "Generic") Report.Note(Where(inside), "armor penetration of one kind of damage counts for all"); if (x != null) return new(pre, $"e_.get(player::{x})", v => $"e_.set(player::{x}, {v});");
		if (m == "SPEED") { Report.Note(Where(inside), "the speed of a kind of damage of its own stays as it is"); return new(pre, "1.0f32", v => $"let _ = {v};"); } string none = m == "CRIT" ? "0.0f32" : "1.0f32"; if (of is "Throwing" or "Default" or "Summon") return new(pre, none, v => $"let _ = {v};");
		// For all: each of vanilla's gets the difference. A mod's own class has only what is added to it.
		if (of == "Generic") return new(pre, none, v => $"more_for_all(e_, ({v}) as f32 - {none}, {(m == "CRIT" ? "true" : "false")});");
		string number = Number("CLASS", of); return new(pre, none, v => m == "CRIT" ? $"e_.add_class({number}, 0.0, (({v}) as f32 - {none}) as i32);" : $"e_.add_class({number}, ({v}) as f32 - {none}, 0);");
	}
	/// Which projectiles and items are of a kind of damage of the mod's own.
	readonly Dictionary<string, List<string>> ofClass = new();
	void OfKind(string what, string of, string name) { string k = what + " " + of; if (!ofClass.TryGetValue(k, out var l)) ofClass[k] = l = new(); l.Add(Name + ":" + name); }
	string IsOfKind(string what, string of, string kind)
	{
		string fn = "is_" + what.ToLowerInvariant() + "_of_" + of.Split(':')[^1]; if (!statics.ContainsKey(fn)) { var all = new List<string>(); foreach (string n in ofClass.GetValueOrDefault(what + " " + of) ?? new()) try { all.Add(Number(what, n)); } catch (Unknown) { } statics[fn] = $"fn {fn}(k: i32) -> bool {{ {(all.Count == 0 ? "false" : "static KNOWN: Known = Known::new(); KNOWN.of(k, || " + string.Join(" || ", all.Select(n => $"k == {n}")) + ")")} }}"; } return $"{fn}({kind})";
	}
	void Class(INamedTypeSymbol t)
	{
		string n = t.Name, like = n.Contains("Melee") ? "melee" : n.Contains("Magic") ? "magic" : n.Contains("Summon") ? "summon" : "ranged"; var o = new Table { ["name"] = Names[t] }; o["title"] = Text(t, "DamageClasses", "DisplayName") is { Length: > 0 } s ? Media.Plain(s).Trim() : Regex.Replace(n, "([a-z0-9])([A-Z])", "$1 $2").ToLowerInvariant(); o["like"] = like;
		Add("equipment.toml", "class", o); Report.Note(n, "for vanilla its weapons are " + like + " weapons"); Report.Did("kinds of damage");
	}

	// ---- Decoration

	/// Variables that hold only decoration that was left out.
	readonly HashSet<ILocalSymbol> bare = new(SymbolEqualityComparer.Default);
	static bool Pretty(ITypeSymbol t)
	{
		for (; t != null; t = t.BaseType) if (t.Name is "Gore" or "Dust" or "SlotId" or "ActiveSound" or "ArmorShaderData" or "MiscShaderData" or "ParticleOrchestraSettings" or "Particle" or "BaseParticle" or "Texture2D" or "SpriteBatch" or "PunchCameraModifier" or "Metaball" or "SoundStyle" or "CombatText" || t.Name.EndsWith("Particle") || t.Name.EndsWith("ParticleSet")) return true; return false;
	}
	readonly Dictionary<IMethodSymbol, bool> pretties = new(SymbolEqualityComparer.Default);
	/// A method that does nothing that counts in the game.
	bool Pretty(IMethodSymbol m, bool answer = false)
	{
		string c = m.ContainingType.Name, f = m.Name;
		if (f is "Send" && m.ContainingType.BaseType is { } above && above.Name.EndsWith("Packet") || c == "Utils" && f is "PlotTileLine" or "PoofOfSmoke") return true;
		if (c is "Gore" or "SoundEngine" or "Dust" or "Lighting" or "ParticleOrchestrator" or "GeneralParticleHandler" or "CombatText" or "PopupText" or "CameraModifierStack" or "EmoteBubble" or "ScreenShakeSystem" or "NetMessage" or "SkyManager" || c == "FilterManager" || f is "SpawnParticle" or "ForceNetUpdate" or "NetSync" || Pretty(m.ContainingType)) return true;
		if (m.DeclaringSyntaxReferences.Length == 0 || !answer && !m.ReturnsVoid || m.IsAbstract || m.Parameters.Any(p => p.RefKind is RefKind.Ref or RefKind.Out)) return false; if (pretties.TryGetValue(m, out bool known)) return known; pretties[m] = false;
		return pretties[m] = Body(m) is IBlockOperation b && b.Operations.Length > 0 && b.Operations.All(o => o is IReturnOperation { ReturnedValue: null } || Ornament(o, true));
	}
	/// Whether something is only there to be seen or heard. `within`: a part of something that is (its variables end with it).
	bool Ornament(IOperation o, bool within = false)
	{
		if (drawing && !within && Leaves(o)) return false;
		switch (o)
		{
			case null or IEmptyOperation or IBranchOperation: return within; case IBlockOperation b: return b.Operations.All(x => Ornament(x, true)) && (within || b.Operations.Length > 0); case IConditionalOperation { Type: null or { SpecialType: SpecialType.System_Void } } c: return Still(c.Condition) && Ornament(c.WhenTrue, true) && (c.WhenFalse == null || Ornament(c.WhenFalse, true));
			case ILoopOperation l: return Ornament(l.Body, true) && (l is not IForLoopOperation f || f.Before.Concat(f.AtLoopBottom).All(x => Ornament(x, true))) && (l is not IWhileLoopOperation w || Still(w.Condition)); case ISwitchOperation s: return s.Cases.All(k => k.Body.All(x => Ornament(x, true))); case ILocalFunctionOperation: return false;
			case IVariableDeclarationGroupOperation g: return g.Declarations.SelectMany(d => d.Declarators).All(d => Pretty(d.Symbol.Type) || (within || Empties(d.GetVariableInitializer()?.Value)) && Still(d.GetVariableInitializer()?.Value) && (within || Hollow(d))); case IExpressionStatementOperation e: return Trinket(Bare(e.Operation), within); case IReturnOperation r: return within && r.ReturnedValue == null;
		}
		return false;
	}
	static IOperation Labeled(IBranchOperation j) { IOperation top = j; while (top.Parent != null) top = top.Parent; return top.Descendants().OfType<ILabeledOperation>().FirstOrDefault(l => SymbolEqualityComparer.Default.Equals(l.Label, j.Target))?.Operation; }
	/// It works out something that is still asked for behind it: a variable from outside that is no decoration itself.
	bool Matters(IOperation o)
	{
		if (o is IVariableDeclarationGroupOperation) return false; if (o.DescendantsAndSelf().Any(x => x is IBranchOperation { BranchKind: BranchKind.GoTo })) return true; var mine = o.DescendantsAndSelf().OfType<IVariableDeclaratorOperation>().Select(v => v.Symbol).ToHashSet<ISymbol>(SymbolEqualityComparer.Default); foreach (var l in o.DescendantsAndSelf().OfType<IForEachLoopOperation>().SelectMany(l => l.Locals)) mine.Add(l);
		var put = o.DescendantsAndSelf().Select(x => x switch { IAssignmentOperation a => Root(a.Target), IIncrementOrDecrementOperation i => Root(i.Target), IArgumentOperation { Parameter.RefKind: RefKind.Ref or RefKind.Out } r => Root(r.Value), _ => null }).Where(l => l != null && !mine.Contains(l) && !bare.Contains(l) && !Pretty(l.Type)).ToHashSet<ISymbol>(SymbolEqualityComparer.Default);
		if (put.Count == 0) return false; var top = o; while (top.Parent != null) top = top.Parent;
		bool In(IOperation x) { for (; x != null; x = x.Parent) if (x == o) return true; return false; }
		return top.Descendants().OfType<ILocalReferenceOperation>().Any(l => put.Contains(l.Local) && !In(l) && !(l.Parent is ISimpleAssignmentOperation a && a.Target == l));
	}
	/// It holds what a variable that was left out says.
	bool Empties(IOperation o) => o != null && o.DescendantsAndSelf().Any(x => x is ILocalReferenceOperation l && bare.Contains(l.Local)); static bool Hollow(IVariableDeclaratorOperation d) => d.Symbol.Type.IsReferenceType;
	/// Nothing is changed by asking for it, but random numbers.
	bool Still(IOperation o) => o == null || !o.DescendantsAndSelf().Any(x => x is IAssignmentOperation { Target: not ILocalReferenceOperation } and not ISimpleAssignmentOperation { Parent: IObjectOrCollectionInitializerOperation } || x is IIncrementOrDecrementOperation { Target: not ILocalReferenceOperation } || x is IInvocationOperation i && (i.TargetMethod.Name is "NewProjectile" or "NewProjectileDirect" or "NewNPC" or "NewNPCDirect" or "NewItem" or "Kill" or "StrikeNPC" or "AddBuff" || i.TargetMethod.DeclaringSyntaxReferences.Length > 0 && i.TargetMethod.ReturnsVoid && !Pretty(i.TargetMethod)));
	bool Trinket(IOperation o, bool within)
	{
		switch (o)
		{
			case IInvocationOperation i: return (Pretty(i.TargetMethod) || i.Instance != null && (Pretty(i.Instance.Type) || Empties(i.Instance))) && i.Arguments.All(a => Still(a.Value)); case IConditionalAccessOperation a: return (Pretty(a.Operation.Type) || Empties(a.Operation)) && Still(a.WhenNotNull); case IObjectCreationOperation n: return Pretty(n.Type);
			case IAssignmentOperation or IIncrementOrDecrementOperation:
				var to = o is IAssignmentOperation s ? s.Target : ((IIncrementOrDecrementOperation)o).Target; if (o is IAssignmentOperation s2 && !Still(s2.Value) && !(Bare(s2.Value) is IInvocationOperation v && Pretty(v.TargetMethod))) return false; if (Bare(to) is IDiscardOperation) return true;
				if (Bare(to) is IMemberReferenceOperation { Member: { Name: "DrawOffsetX" or "DrawOriginOffsetX" or "DrawOriginOffsetY" or "DrawHeldProjInFrontOfHeldItemAndArms" or "noLightEmittence" or "TextureAssets" or "DamageType" or "setBonus" or "hideVisualAccessory" or "HitSound" or "DeathSound" or "v3_1" or "v2_1" or "c_1" or "f_1" or "UseSound" or "noUseGraphic" or "frame" or "AIType", ContainingType.Name: "Item" or "ModProjectile" or "ModNPC" or "Dust" or "Projectile" or "Player" or "NPC" or "DelegateMethods" } }) return true;
				for (to = Bare(to); ; to = Bare(to is IMemberReferenceOperation m ? m.Instance : ((IArrayElementReferenceOperation)to).ArrayReference)) { if (to != null && Pretty(to.Type) || to is IInvocationOperation { Type.Name: "Dust" }) return true; if (to is ILocalReferenceOperation l) return bare.Contains(l.Local) || within && !l.Local.IsRef; if (to is not (IMemberReferenceOperation { Instance: not null } or IArrayElementReferenceOperation)) return false; }
		}
		return false;
	}
	/// Variables whose value is not known any more, for what gave it is left out.
	readonly HashSet<ILocalSymbol> gone = new(SymbolEqualityComparer.Default);
	static ILocalSymbol Root(IOperation o) { for (o = Bare(o); ; o = Bare(o)) switch (o) { case IDeclarationExpressionOperation d: o = d.Expression; break; case ILocalReferenceOperation l: return l.Local; case IMemberReferenceOperation { Instance: { } i } m when i.Type?.IsValueType == true: o = i; break; case IArrayElementReferenceOperation a: o = a.ArrayReference; break; default: return null; } }
	/// Whether a statement can be left out alone: one of the many that stand beside each other in the long methods of what stands over everything (a player, all NPCs),
	/// each for another accessory or creature. Nothing in it may leave the method, and what it would have worked out is not used any more (`gone`).
	bool Apart(IOperation o)
	{
		if (drawing && Leaves(o)) return false; if (loose) return Alone(o); if (Small(o)) return true; if (!Leavable || !Alone(o)) return false;
		// What would be left out instead: the next larger piece that may be, or the whole method. A long one is not given up for one line.
		IOperation larger = o.Parent; for (; larger?.Parent != null; larger = larger.Parent) if (larger.Parent is IBlockOperation or ISwitchCaseOperation && Small(larger)) break;
		return larger != null && Steps(larger) > 8;
	}
	static int Steps(IOperation o) => o.DescendantsAndSelf().Count(x => x is IExpressionStatementOperation or IVariableDeclarationGroupOperation or IReturnOperation);
	bool Leavable => inside is { ReturnsVoid: true } && Kind(inside.ContainingType) is "ModNPC" or "ModProjectile" or "ModItem" or "ModBuff" or "ModPlayer" or "GlobalNPC" or "GlobalProjectile" or "GlobalItem" or "GlobalBuff" or "ModSystem" || inside is { ReturnsVoid: true } && Family(inside.ContainingType) != null;
	bool Alone(IOperation o) => o is not (IBlockOperation or IReturnOperation or IBranchOperation or ILabeledOperation) && Ours(o) && !o.DescendantsAndSelf().Any(x => x is IReturnOperation && !inside.ReturnsVoid && inside.Name != "PreAI" && !InLambda(x, o) || x is IBranchOperation b && !Within(b, o));
	bool Small(IOperation o)
	{
		if (inside is not { ReturnsVoid: true } || Kind(inside.ContainingType) is not ("ModNPC" or "ModProjectile" or "ModItem" or "ModBuff" or "ModPlayer" or "GlobalNPC" or "GlobalProjectile" or "GlobalItem" or "GlobalBuff" or "GlobalTile" or "ModSystem") && Family(inside.ContainingType) == null && !Awake.Contains(inside.Name) && inside.Name != ".cctor" || o is IBlockOperation or IReturnOperation or IBranchOperation) return false;
		if (o.DescendantsAndSelf().Any(x => x is IReturnOperation && !InLambda(x, o) || x is IBranchOperation b && !Within(b, o))) return false;
		for (var p = o.Parent; ; p = p.Parent) { if (p is ILabeledOperation) p = p.Parent; if (p is ISwitchCaseOperation { Body.Length: > 2, Parent: ISwitchOperation from }) { p = from; continue; } if (p is not IBlockOperation b) return false; if (b.Parent is null or IMethodBodyOperation or IConstructorBodyOperation) return b.Operations.Length > 1; if (b.Operations.Length < (Kind(inside.ContainingType) is "ModNPC" or "ModProjectile" ? 3 : 5) || b.Parent is not IConditionalOperation { Type: null or { SpecialType: SpecialType.System_Void } } c) return false; p = c; }
	}
	/// The second try of a method that was lost as a whole.
	bool loose;
	/// What stands before `{ Fake: false }` while it is looked at.
	string matched;
	/// A statement of the method itself, not of a function within it.
	static bool Ours(IOperation o) { for (var p = o.Parent; p != null; p = p.Parent) if (p is IAnonymousFunctionOperation or ILocalFunctionOperation) return false; return o.Parent is IBlockOperation or ISwitchCaseOperation; }
	static bool InLambda(IOperation x, IOperation top) { for (; x != null && x != top; x = x.Parent) if (x is IAnonymousFunctionOperation or ILocalFunctionOperation) return true; return false; }
	static bool Within(IBranchOperation b, IOperation top) => top.DescendantsAndSelf().Any(x => x is ILoopOperation l && (SymbolEqualityComparer.Default.Equals(l.ExitLabel, b.Target) || SymbolEqualityComparer.Default.Equals(l.ContinueLabel, b.Target)) || x is ISwitchOperation s && SymbolEqualityComparer.Default.Equals(s.ExitLabel, b.Target));
	/// How many steps are left out of what stands in for vanilla's own AI: a boss that does half of its things is worse than vanilla's, which runs when there is none.
	readonly Dictionary<ISymbol, int> lacks = new(SymbolEqualityComparer.Default);
	const string TooMuch = "too much of it is missing, so vanilla's own runs";
	bool InsteadOfVanillas => inside != null && Family(inside.ContainingType) != null && Kind(inside.ContainingType) == null && inside.ContainingType.GetMembers("AI").OfType<IMethodSymbol>().Any(m => m.IsOverride && m.ReturnType.SpecialType == SpecialType.System_Boolean);
	/// A statement; one that is only decoration and not known is left out alone.
	string S(IOperation o)
	{
		var needs = now == null ? null : new HashSet<Made>(now.Needs);
		if (o is IExpressionStatementOperation { Operation: IAssignmentOperation { Target: IMemberReferenceOperation { Member: { IsStatic: false } into } } } && IsOwn(into.ContainingType)) { try { Type(into.ContainingType, o); if (missing.Contains(into)) return ""; } catch (Unknown) { } }
		try { return S1(o); }
		catch (Unknown e) when (o is not IBlockOperation && !e.Message.Contains(TooMuch) && inside?.MethodKind != MethodKind.AnonymousFunction && Ornament(o) && !Matters(o))
		{
			if (needs != null) now.Needs = needs; if (o is IVariableDeclarationGroupOperation g) foreach (var d in g.Declarations.SelectMany(d => d.Declarators)) bare.Add(d.Symbol);
			string why = e.Message; Report.Note(Where(inside), "left out, it is only seen, heard or sent: " + why); return "";
		}
		catch (Unknown e) when (!e.Message.Contains(TooMuch) && Apart(o))
		{
			if (needs != null) now.Needs = needs; foreach (var x in o.DescendantsAndSelf()) { if (x is IVariableDeclaratorOperation v) gone.Add(v.Symbol); if (x is IAssignmentOperation a && Root(a.Target) is { } r) gone.Add(r); if (x is IIncrementOrDecrementOperation n && Root(n.Target) is { } r2) gone.Add(r2); if (x is IArgumentOperation { Parameter.RefKind: RefKind.Ref or RefKind.Out } g && Root(g.Value) is { } r3) gone.Add(r3); if (x is IDeclarationPatternOperation { DeclaredSymbol: ILocalSymbol p }) gone.Add(p); if (x is IRecursivePatternOperation { DeclaredSymbol: ILocalSymbol p2 }) gone.Add(p2); }
			int big = Steps(o); if (InsteadOfVanillas) { lacks[inside] = lacks.GetValueOrDefault(inside) + big; if (lacks[inside] > 25) throw new Unknown(o, TooMuch); } Report.Miss(Where(inside), (big > 8 ? $"a part of it ({big} steps) is left out: " : "a part of it is left out: ") + e.Message); return "";
		}
	}
}
