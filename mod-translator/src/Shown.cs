// What a mod draws in the world: `PreDraw`, `PostDraw` and `GetAlpha` of its projectiles and creatures, and Calamity's particles. All of it is asked for once a
// tick, for the one who plays here, and lies at the place among vanilla's things where it would have been drawn. `rt/src/shown.rs` is what it writes for.
using System; using System.Collections.Generic; using System.Linq; using System.Text;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	/// Where its picture is, as `Texture` says it.
	string PathOf(INamedTypeSymbol t)
	{
		for (var c = t; c is { DeclaringSyntaxReferences.Length: > 0 }; c = c.BaseType)
			if (c.GetMembers("Texture").OfType<IPropertySymbol>().FirstOrDefault()?.GetMethod?.DeclaringSyntaxReferences.FirstOrDefault()?.GetSyntax() is { } d)
			{
				var model = Model(d.SyntaxTree); string said = d.DescendantNodesAndSelf().OfType<ExpressionSyntax>().Select(e => model.GetConstantValue(e)).FirstOrDefault(v => v.HasValue && v.Value is string).Value as string; if (!string.IsNullOrEmpty(said)) return said; break;
			}
		return t.ToDisplayString().Replace('.', '/');
	}
	/// A path that is known now: a text, the `Texture` of the class itself, and what is put together of them.
	string PathIn(IOperation o) { o = Bare(o); return o is IPropertyReferenceOperation { Property.Name: "Texture" } p && (p.Instance == null || Bare(p.Instance) is IInstanceReferenceOperation) && (self ?? inside?.ContainingType) is { } who ? PathOf(who) : o is IBinaryOperation { OperatorKind: BinaryOperatorKind.Add } b && PathIn(b.LeftOperand) is { } x && PathIn(b.RightOperand) is { } y ? x + y : Value(o) as string; }
	/// The picture that a class gives one of its variables when the mod is loaded; those methods are not run, only read. Null when it is not one known picture.
	string PictureAtStart(ISymbol member)
	{
		if (!member.IsStatic) return null;
		var given = new[] { "SetStaticDefaults", "Load", "PostSetupContent" }.SelectMany(n => member.ContainingType.GetMembers(n).OfType<IMethodSymbol>()).Select(Body).Where(b => b != null)
			.SelectMany(b => b.Descendants().OfType<ISimpleAssignmentOperation>()).Where(w => w.Target is IMemberReferenceOperation r && SymbolEqualityComparer.Default.Equals(r.Member, member)).Select(w => Bare(w.Value)).ToList();
		if (given.Count != 1 || given[0] is not IInvocationOperation { TargetMethod: { Name: "Request" } m } i || m.TypeArguments.Length != 1 || m.TypeArguments[0].Name != "Texture2D" || PathIn(i.Arguments.OrderBy(x => x.Parameter.Ordinal).First().Value) is not { } path) return null;
		try { return PictureOf(m.ContainingType.Name == "AssetRepository" ? Mod.Name + "/" + path : path, i); } catch (Unknown) { Report.Note(Where(member), "its picture is not known: " + path); return null; }
	}
	string PicOf(INamedTypeSymbol t) { try { return PictureOf(PathOf(t), null); } catch (Unknown) { return "Pic(\"\", 0, 0)"; } }
	/// `TextureAssets.Projectile[kind]`: only the mod's own are known.
	string Pictures(string kind)
	{
		string n = "PICTURES_" + kind.ToUpperInvariant(), of = kind == "Npc" ? "ModNPC" : kind == "Item" ? "ModItem" : "ModProjectile"; if (statics.ContainsKey(n)) return n; statics[n] = "";
		var all = things.Where(t => Kind(t) == of && !Gone.Contains(of[3..].ToLowerInvariant() + ":" + Names[t])).Select(t => (Numbered: Number(of[3..].ToUpperInvariant(), Key(t)), Pic: PicOf(t))).Where(x => !x.Pic.StartsWith("Pic(\"\"")).ToList();
		statics[n] = $"thread_local! {{ static {n}: Pictures = pictures(&[{string.Join(", ", all.Select(x => $"({x.Numbered}, {x.Pic})"))}]); }}"; return n;
	}

	void Shows(Hooking hook)
	{
		foreach (bool shot in new[] { true, false })
		{
			string w = shot ? "Projectile" : "Npc", own = shot ? "ModProjectile" : "ModNPC", global = shot ? "GlobalProjectile" : "GlobalNPC", light = shot ? "&mut Rgb" : "Rgb", K = shot ? "Shots" : "Shows"; var lines = new List<string>(); var all = new List<string>();
			foreach (var t in things.Where(t => Kind(t) == own && !Gone.Contains(own[3..].ToLowerInvariant() + ":" + Names[t])))
			{
				string pre = hook(t, "PreDraw"), post = hook(t, "PostDraw"), alpha = hook(t, "GetAlpha"); if (pre == null && post == null && (alpha == null || !shot)) continue; bool cut = pre != null && made.Values.Any(m => m.Name == pre && Cut(m));
				string give = shot ? "p, c" : "p, The, corner(), c", mine = columned.TryGetValue(t, out var by) ? $"(|p, c| {{ one_number(p, {by.wide}, {by.high}); {pre}({give}) }}) as fn({w}, {light}) -> bool" : $"(|p, c| {pre}({give})) as fn({w}, {light}) -> bool";
				// Without a PreDraw of its own its color is all that differs: it is drawn here as vanilla would, in that color.
				if (pre == null) mine = alpha != null && shot ? $"(|p, c| {{ if let Some(own) = {alpha}(p, *c) {{ usual(p, {PicOf(t)}, own); false }} else {{ true }} }}) as fn({w}, {light}) -> bool" : null;
				lines.Add($"({Number(own[3..].ToUpperInvariant(), Key(t))}, {K} {{ before: {(mine == null ? "None" : $"Some({mine})")}, cut: {(cut ? "true" : "false")}, after: {(post == null ? "None" : $"Some((|p, c| {post}({give})) as fn({w}, Rgb))")}, picture: {PicOf(t)} }})");
			}
			foreach (var t in things.Where(t => Kind(t) == global))
			{
				string pre = hook(t, "PreDraw"), post = hook(t, "PostDraw"); if (pre == null && post == null) continue; string me = PerEntity(t) ? "p, " : "", give = shot ? $"{me}p, c" : $"{me}p, The, corner(), c", asks = hook(t, "AppliesToEntity") is { } f ? $"!{f}({me}p, true) || " : "";
				all.Add($"{K} {{ before: {(pre == null ? "None" : $"Some((|p, c| {asks}{pre}({give})) as fn({w}, {light}) -> bool)")}, cut: {(pre != null && made.Values.Any(m => m.Name == pre && Cut(m)) ? "true" : "false")}, after: {(post == null ? "None" : $"Some((|p, c| {{ if {(asks == "" ? "false" : asks[..^4])} {{ return }} {post}({give}) }}) as fn({w}, Rgb))")}, picture: Pic(\"\", 0, 0) }}");
			}
			if (lines.Count + all.Count == 0) continue; string N = "SHOWS_" + w.ToUpperInvariant(); statics[N] = $"thread_local! {{ static {N}: (std::collections::BTreeMap<i32, {K}>, Vec<{K}>) = ([{string.Join(",\n", lines)}].into_iter().collect(), vec![{string.Join(",\n", all)}]); }}";
			if (lines.Count == 0) statics[N] = statics[N].Replace("([].into_iter().collect()", "(std::collections::BTreeMap::new()"); draws.Add($"{N}.with(|s| show_{w.ToLowerInvariant()}s(&s.0, &s.1));"); for (int n = 0; n < lines.Count; n++) Report.Did("things that draw themselves");
		}
		if (sparks != null) { ticksHere.Add("sparks_tick();"); draws.Add("sparks_draw();"); }
	}
	/// Something of it was left out.
	bool Cut(Made m) { var seen = new HashSet<Made>(); bool Go(Made x) => seen.Add(x) && (x.Cut || x.Needs.Any(Go)); return Go(m); }
	readonly List<string> ticksHere = new();

	// ---- Calamity's particles: its own handler sorts them for XNA; here they are one list.

	INamedTypeSymbol sparks;
	/// null: not a call of the handler.
	string Spark(IInvocationOperation i)
	{
		var m = i.TargetMethod; if (m.ContainingType.Name != "GeneralParticleHandler" || m.Name is not ("SpawnParticle" or "QueueParticleForNextFrame" or "RemoveParticle" or "GetTexture" or "FreeSpacesAvailable")) return null;
		var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToArray(); if (m.Name == "FreeSpacesAvailable") return "2000"; Sparks(i);
		if (m.Name == "GetTexture") return $"spark_picture({E(a[0])})"; if (m.Name == "RemoveParticle") return $"spark_gone({E(a[0])})"; string layer = a.Length > 2 && !(a[2].ConstantValue is { HasValue: true, Value: null }) && a[2] is not IDefaultValueOperation && !(Bare(a[2]).ConstantValue is { HasValue: true, Value: null }) ? E(a[2]) : "None"; return $"spark({E(a[0])}, {layer})";
	}
	void Sparks(IOperation at)
	{
		if (sparks != null) { foreach (var d in sparkNeeds) now?.Needs.Add(d); return; } var t = C.GetSymbolsWithName("Particle", SymbolFilter.Type).OfType<INamedTypeSymbol>().FirstOrDefault(x => Family(x) != null) ?? throw new Unknown(at, "its particles"); string rust = Type(t, at); sparks = t; string F(string n) => PlaceOf(Members(t).First(m => m.Name == n));
		string Ask(string n) { for (var c = t; c != null; c = c.BaseType) if (c.GetMembers(n).FirstOrDefault() is { } x) { var m = x as IMethodSymbol ?? ((IPropertySymbol)x).GetMethod; var d = BodyOf(m, at) ?? Translate(m); sparkNeeds.Add(d); return d.Name; } throw new Unknown(at, "its particles"); }
		string update = Ask("Update"), dies = Ask("SetLifetime"), adds = Ask("UseAdditiveBlend"), half = Ask("UseHalfTransparency"), own = Ask("UseCustomDraw"), draw = Ask("CustomDraw"), variants = Ask("FrameVariants"), important = Ask("Important"); foreach (var d in sparkNeeds) now?.Needs.Add(d);
		string pictures = string.Join(", ", Family(t).Where(c => !c.IsAbstract).Select(c => (Number1(c), PicOf(c))).Where(x => !x.Item2.StartsWith("Pic(\"\"")).Select(x => $"({x.Item1}, {x.Item2})"));
		statics["SPARKS"] = $$"""
			thread_local! {
			static SPARKS: std::cell::RefCell<Vec<{{rust}}>> = const { std::cell::RefCell::new(Vec::new()) };
			static SPARK_PICTURES: Pictures = pictures(&[{{pictures}}]);
			}
			fn spark_picture(class: i32) -> Pic { SPARK_PICTURES.with(|p| p.get(&class).copied().unwrap_or(Pic("", 0, 0))) }
			fn spark(p: {{rust}}, layer: Option<i32>) {
			if p.is_null() || of_world(world::SIDE) == 2.0 || SPARKS.with_borrow(|s| s.len()) >= 2000 && !{{important}}(p.clone()) { return }
			p.put_{{F("Type")}}(p.class()); if let Some(l) = layer { p.put_{{F("DrawLayer")}}(l); } SPARKS.with_borrow_mut(|s| s.push(p));
			}
			fn spark_gone(p: {{rust}}) { SPARKS.with_borrow_mut(|s| s.retain(|x| *x != p)) }
			fn sparks_tick() {
			for p in SPARKS.with_borrow(|s| s.clone()) { p.put_{{F("Position")}}(p.{{F("Position")}}() + p.{{F("Velocity")}}()); p.put_{{F("Time")}}(p.{{F("Time")}}() + 1); {{update}}(p); }
			SPARKS.with_borrow_mut(|s| s.retain(|p| !(p.{{F("Time")}}() >= p.{{F("Lifetime")}}() && {{dies}}(p.clone())) && p.{{F("Time")}}() < 36000));
			}
			fn sparks_draw() {
			for p in SPARKS.with_borrow(|s| s.clone()) { in_place(layer_place(p.{{F("DrawLayer")}}()), || {
			add_up({{adds}}(p.clone())); let half = {{half}}(p.clone()); if {{own}}(p.clone()) { {{draw}}(p.clone(), The); return }
			let (pic, at) = (spark_picture(p.class()), p.{{F("Position")}}()); let c = p.{{F("Color")}}(); let c = if p.{{F("AffectedByLight")}}() { c.times(lit((at.0 / 16.0) as i32, (at.1 / 16.0) as i32)) } else { c }; let c = if half { c.multiplied() } else { c };
			let part = pic.frame(1, {{variants}}(p.clone()).max(1), 0, p.{{F("Variant")}}(), 0, 0); let s = p.{{F("Scale")}}(); sprite_at(pic, at - corner(), Some(part), c, p.{{F("Rotation")}}(), V2(part.2 as f32 * 0.5, part.3 as f32 * 0.5), V2(s, s), 0);
			}); }
			}
			""";
	}
	readonly HashSet<Made> sparkNeeds = new();
}
