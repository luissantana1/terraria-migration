// Tiles and walls: which of vanilla's one is laid out as, and what falls from creatures by the rules of tModLoader and of the mod's own helpers.
using System; using System.Collections.Generic; using System.Linq; using System.Text; using System.Text.RegularExpressions;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	static readonly Dictionary<string, string> ByAdjacent = new() { ["Trophy"] = "Painting3X3", ["Platform"] = "Platforms", ["Chest"] = "Containers", ["Table"] = "Tables", ["Lantern"] = "HangingLanterns", ["Candle"] = "Candles", ["Bookcase"] = "Bookcases", ["WorkBench"] = "WorkBenches", ["Sofa"] = "Benches", ["Bench"] = "Benches", ["Sink"] = "Sinks", ["Lamp"] = "Lamps", ["Dresser"] = "Dressers", ["Bathtub"] = "Bathtubs", ["Clock"] = "GrandfatherClocks", ["Chandelier"] = "Chandeliers", ["Bed"] = "Beds", ["DoorOpen"] = "OpenDoor", ["DoorClosed"] = "ClosedDoor", ["Chair"] = "Chairs", ["Candelabra"] = "Candelabras", ["Piano"] = "Pianos", ["Torch"] = "Torches", ["Bar"] = "MetalBars", ["Fountain"] = "WaterFountain" };
	/// Of each size one of vanilla that only stands there.
	static readonly Dictionary<(int, int), string> BySize = new() { [(1, 1)] = "SmallPiles1x1Echo", [(1, 2)] = "LavaLamp", [(2, 1)] = "SmallPiles2x1Echo", [(2, 2)] = "PlantDetritus2x2Echo", [(3, 2)] = "PlantDetritus3x2Echo", [(2, 3)] = "Statues", [(6, 4)] = "Painting6X4", [(4, 2)] = "PicnicTable" };
	static readonly Dictionary<string, (int W, int H)> Shapes = new() { ["Style1x1"] = (1, 1), ["StyleOnTable1x1"] = (1, 1), ["Style1x2"] = (1, 2), ["Style2x1"] = (2, 1), ["Style2x2"] = (2, 2), ["Style3x2"] = (3, 2), ["Style2xX"] = (2, 3), ["Style1xX"] = (1, 3), ["Style3x3"] = (3, 3), ["Style3x4"] = (3, 4), ["Style4x2"] = (4, 2), ["Style6x3"] = (6, 3), ["Style5x4"] = (5, 4), ["Style3x3Wall"] = (3, 3) };
	class Built { public readonly Dictionary<string, object> Is = new(); public string As, Shape; public int? W, H; public object Drop; public HashSet<IMethodSymbol> Seen = new(SymbolEqualityComparer.Default); }
	/// What a class of a tile says of itself, also through the mod's own helpers (`this.SetUpTable(...)`).
	void Build(IMethodSymbol m, Built b, Dictionary<IParameterSymbol, object> given)
	{
		if (m == null || !b.Seen.Add(m) || Body(m) is not { } body) return;
		object V(IOperation o) => Bare(o) is IParameterReferenceOperation p && given.TryGetValue(p.Parameter, out object v) ? v : Value(o);
		foreach (var s in Statements(body))
		{
			if (s is not IExpressionStatementOperation { Operation: var e }) continue; e = Bare(e);
			if (e is ISimpleAssignmentOperation a)
			{
				var v = V(a.Value); string n = a.Target switch { IArrayElementReferenceOperation { ArrayReference: IMemberReferenceOperation f } => f.Member.Name, IMemberReferenceOperation f => f.Member.Name, _ => null }; if (n == null || v == null) continue;
				if (a.Target is IMemberReferenceOperation { Instance: IMemberReferenceOperation { Member.Name: "newTile" } }) { if (n == "Width") b.W = Convert.ToInt32(v); if (n == "Height") b.H = Convert.ToInt32(v); } else if (v is not Named || n is "DustType" or "HitSound") b.Is[n] = v;
			}
			else if (e is IInvocationOperation i)
			{
				string f = i.TargetMethod.Name; if (f == "CopyFrom" && i.Arguments[0].Value is IMemberReferenceOperation { Member.Name: var shape } && i.Instance is IMemberReferenceOperation { Member.Name: "newTile" }) { b.Shape = shape; continue; }
				if (f == "RegisterItemDrop") { b.Drop ??= V(i.Arguments.First(x => x.Parameter.Ordinal == 0).Value); continue; }
				if (f.StartsWith("SetUp") && ByAdjacent.TryGetValue(f[5..], out string like)) b.As ??= like; if (i.TargetMethod.DeclaringSyntaxReferences.Length == 0) continue;
				var more = new Dictionary<IParameterSymbol, object>(SymbolEqualityComparer.Default); var to = i.TargetMethod.ReducedFrom ?? i.TargetMethod; foreach (var x in i.Arguments) if (V(x.Value) is { } v) foreach (var p in to.Parameters.Where(p => p.Name == x.Parameter.Name)) more[p] = v; if ((to.IsAbstract || to.IsVirtual) && Bare(i.Instance ?? i) is IInstanceReferenceOperation && concrete != null && Own(concrete, to.Name) is { } its) to = its; Build(to.OriginalDefinition, b, more);
			}
		}
	}
	void Tile(INamedTypeSymbol t)
	{
		concrete = t; var b = new Built(); for (var m = Own(t, "SetStaticDefaults"); m != null; m = Own(m.ContainingType.BaseType, "SetStaticDefaults")) Build(m, b, new(SymbolEqualityComparer.Default)); if (b.Seen.Count == 0) { Report.Miss(t.Name, "a tile that says nothing of itself"); return; }
		bool Is(string n) => b.Is.GetValueOrDefault(n) is true; bool own = false; string name = Names[t], like = b.As; if (b.Shape != null && Shapes.TryGetValue(b.Shape, out var size)) { b.W ??= size.W; b.H ??= size.H; }
		if (like == null && Is("BasicChest")) like = "Containers"; if (like == null && b.Shape == "StyleTorch") like = "Torches"; if (like == null && Is("tileFrameImportant") && b.Shape == "Style1x2Top") like = (b.H ?? 2) switch { 3 => "Banners", 2 => "HangingLanterns", _ => null }; if (like == null && Is("tileFrameImportant")) { like = b.Shape == "Style3x3Wall" ? "Painting3X3" : Is("tileSolidTop") && (b.W, b.H) == (3, 2) ? "Tables" : BySize.GetValueOrDefault((b.W ?? 1, b.H ?? 1)); if (like == null) { like = "PlantDetritus3x2Echo"; own = true; } }
		if (like == null && !Is("tileSolid") && !Is("tileFrameImportant")) { if (t.Name.Contains("Vine") || t.Name.Contains("Hanging")) like = "Vines"; else if (t.Name.Contains("Living") && t.Name.Contains("Fire")) like = "LivingFire"; if (like != null) Report.Note(t.Name, "a tile that stands as vanilla's " + like); }
		if (like == null) { if (!Is("tileSolid")) { Report.Miss(t.Name, "a tile that is not solid and no furniture (grass, vines)"); Gone.Add("tile:" + name); return; } like = Is("Ore") || Is("tileSpelunker") ? "Cobalt" : Is("Falling") ? "Sand" : Is("tileBrick") || !Is("tileMergeDirt") ? "GrayBrick" : "Stone"; }
		var o = new Table { ["name"] = name, ["like"] = like }; if (own) o["size"] = new Plain($"[{b.W ?? 1}, {b.H ?? 1}]"); o["title"] = Text(t, "Tiles", "MapEntry") is { Length: > 0 } s ? Media.Plain(s) : Text(t, "Tiles", "DisplayName") is { Length: > 0 } s2 ? Media.Plain(s2) : Regex.Replace(Regex.Replace(t.Name, "(Tile|Placed)$", ""), "([a-z0-9])([A-Z])", "$1 $2");
		if (Picture(t, name + "_tile") == null) { Report.Miss(t.Name, "a tile without a picture of its own"); Gone.Add("tile:" + name); return; }
		if (b.Is.GetValueOrDefault("MinPick") is { } pick) o["min_pick"] = Convert.ToInt32(pick); if (b.Is.GetValueOrDefault("MineResist") is { } hard && Convert.ToDouble(hard) is >= 0.01 and <= 1000) o["hardness"] = Convert.ToDouble(hard);
		if (b.Drop != null && Vanilla("ItemID", b.Drop) is { } drop) o["drop"] = drop; if (Own(t, "ModifyLight") is { } l && Lit(l) is { } light)
		{
			o["light"] = light; inFile.Add(l);
			if (Body(l).DescendantsAndSelf().OfType<IConditionalOperation>().Select(x => Bare(x.Condition)).OfType<IBinaryOperation>().Where(x => x.OperatorKind == BinaryOperatorKind.LessThan && x.LeftOperand.Syntax.ToString().EndsWith("TileFrameX")).Select(x => Value(x.RightOperand)).FirstOrDefault(v => v is int or long) is { } lamp) o["light_below"] = lamp;
		}
		if (Shines(t) is { } shines && Picture(t, name + "_tile_glow", shines.More, shines.Path) != null) Report.Did("tiles that glow");
		if (like == "ClosedDoor") { var other = things.FirstOrDefault(x => Kind(x) == "ModTile" && x.Name == t.Name.Replace("Closed", "Open")); if (other == null || SymbolEqualityComparer.Default.Equals(other, t)) { Report.Miss(t.Name, "a door without the open one"); Gone.Add("tile:" + name); return; } o["open"] = Name + ":" + Names[other]; }
		Add("tiles.toml", "tile", o); Report.Did("tiles"); if (Kind(t) == "ModTile" && b.As == null && Is("tileFrameImportant")) Report.Note(t.Name, "a tile that stands as vanilla's " + like);
	}
	/// The picture it draws over itself as bright as it is (`GlowTexture` in `PostDraw`): what comes behind its own picture's name, or another name.
	(string More, string Path)? Shines(INamedTypeSymbol t)
	{
		if (Own(t, "PostDraw") is not { } draw || Body(draw) is not { } b || b.DescendantsAndSelf().OfType<IFieldReferenceOperation>().FirstOrDefault(x => x.Field.Name.Contains("Glow") && x.Field.Type.Name == "Asset") is not { } glow) return null;
		for (var at = t; at != null; at = at.BaseType) foreach (var m in at.GetMembers().OfType<IMethodSymbol>().Where(m => m.Name is "SetStaticDefaults" or "SetupStatic" or "SafeSetStaticDefaults" or "PostDraw" && m.DeclaringSyntaxReferences.Length > 0))
			foreach (var s in Body(m)?.DescendantsAndSelf().OfType<ISimpleAssignmentOperation>() ?? Array.Empty<ISimpleAssignmentOperation>()) if (s.Target is IFieldReferenceOperation f && f.Field.Name == glow.Field.Name && s.Value.DescendantsAndSelf().OfType<IInvocationOperation>().FirstOrDefault(x => x.TargetMethod.Name == "Request") is { } ask && ask.Arguments.Length > 0)
			{
				inFile.Add(draw); var name = Bare(ask.Arguments[0].Value); if (name.ConstantValue is { HasValue: true, Value: string whole }) return ("", whole);
				if (name is IBinaryOperation { RightOperand.ConstantValue: { HasValue: true, Value: string more } } sum && Bare(sum.LeftOperand) is IPropertyReferenceOperation { Property.Name: "Texture" }) return (more, null);
			}
		return null;
	}
	Plain Lit(IMethodSymbol m)
	{
		var c = new double[3]; int n = 0; if (Body(m) is not { } b) return null; foreach (var s in b.DescendantsAndSelf().OfType<ISimpleAssignmentOperation>()) if (s.Target is IParameterReferenceOperation { Parameter: { RefKind: RefKind.Ref, Ordinal: >= 2 and <= 4 } p }) { if (Value(s.Value) is not { } v || v is string or bool or Named) return null; if (c[p.Ordinal - 2] == 0) { c[p.Ordinal - 2] = Math.Clamp(Convert.ToDouble(v), 0, 2); n++; } }
		return n == 0 || c.Sum() == 0 ? null : new Plain("[" + string.Join(", ", c.Select(x => x.ToString("0.0###", System.Globalization.CultureInfo.InvariantCulture))) + "]");
	}
	void Wall(INamedTypeSymbol t)
	{
		var b = new Built(); Build(Own(t, "SetStaticDefaults"), b, new(SymbolEqualityComparer.Default)); string name = Names[t]; var o = new Table { ["name"] = name, ["like"] = b.Is.GetValueOrDefault("wallHouse") is true ? "GrayBrick" : "DirtUnsafe" };
		if (Picture(t, name + "_wall") == null) { Report.Miss(t.Name, "a wall without a picture of its own"); Gone.Add("wall:" + name); return; } if (b.Drop != null && Vanilla("ItemID", b.Drop) is { } drop) o["drop"] = drop; Add("tiles.toml", "wall", o); Report.Did("walls");
	}
	/// `Item.DefaultToPlaceableTile(...)` and its like: the values it stands for. False: not known.
	bool Defaults(IInvocationOperation i, Dictionary<string, object> all)
	{
		if (!i.TargetMethod.Name.StartsWith("DefaultTo")) return false; var a = i.Arguments.Where(x => x.Parameter.Type.Name != "Item").OrderBy(x => x.Parameter.Ordinal).Select(x => Value(x.Value)).ToList();
		void Set(params (string, object)[] v) { foreach (var (k, x) in v) all[k] = x; }
		switch (i.TargetMethod.Name)
		{
			case "DefaultToPlaceableTile" or "DefaultToTorch" when a.Count > 0 && a[0] is { } tile: Set(("width", 12), ("height", 12), ("maxStack", 9999), ("useTurn", true), ("autoReuse", true), ("useAnimation", 15), ("useTime", 10), ("consumable", true), ("useStyle", 1), ("createTile", tile)); if (a.Count > 1 && a[1] is not (null or 0 or bool)) all["placeStyle"] = a[1]; return true;
			case "DefaultToPlaceableWall" when a.Count > 0 && a[0] is { } wall: Set(("width", 12), ("height", 12), ("maxStack", 9999), ("useTurn", true), ("autoReuse", true), ("useAnimation", 15), ("useTime", 7), ("consumable", true), ("useStyle", 1), ("createWall", wall)); return true;
			case "DefaultToFood" when a.Count >= 4 && !a.Take(4).Contains(null): Set(("width", a[0]), ("height", a[1]), ("maxStack", 9999), ("consumable", true), ("useAnimation", 17), ("useTime", 17), ("useStyle", 2), ("buffType", a[2]), ("buffTime", a[3]), ("UseSound", new Named("Item2"))); return true;
			case "DefaultToHealingPotion" when a.Count >= 3 && !a.Take(3).Contains(null): Set(("width", a[0]), ("height", a[1]), ("healLife", a[2]), ("maxStack", 9999), ("consumable", true), ("potion", true), ("useAnimation", 17), ("useTime", 17), ("useStyle", 9)); return true;
			case "DefaultToVanitypet" when a.Count >= 2 && !a.Take(2).Contains(null): Set(("width", 16), ("height", 30), ("shoot", a[0]), ("buffType", a[1]), ("useAnimation", 20), ("useTime", 20), ("useStyle", 1), ("noMelee", true)); return true;
		}
		return false;
	}

	// ---- Drops

	/// `new Fraction(1, 4)`, 4: how often.
	(long, long)? Often(IOperation o)
	{
		o = Bare(o); if (o is IObjectCreationOperation { Type.Name: "Fraction", Arguments: { Length: 2 } a } && Whole(a[0].Value) is { } x && Whole(a[1].Value) is { } y && y > 0) return (x, y); if (o.Type?.Name == "Fraction" && o is IMemberReferenceOperation { Member: { IsStatic: true, DeclaringSyntaxReferences.Length: 1 } m }) { var d = m.DeclaringSyntaxReferences[0].GetSyntax().DescendantNodes().OfType<Microsoft.CodeAnalysis.CSharp.Syntax.BaseObjectCreationExpressionSyntax>().FirstOrDefault(); return d == null ? null : Often(Model(d.SyntaxTree).GetOperation(d)); }
		return Whole(o) is { } n && n > 0 ? (1, n) : null;
	}
	record Rule(string When, long Of, long Out, bool Never = false);
	/// What a local variable that is written once begins with.
	static IOperation FromLocal(IOperation o)
	{
		if (Bare(o) is not ILocalReferenceOperation l) return o; IOperation top = o; while (top.Parent != null) top = top.Parent;
		return top.DescendantsAndSelf().OfType<IVariableDeclaratorOperation>().FirstOrDefault(d => SymbolEqualityComparer.Default.Equals(d.Symbol, l.Local))?.GetVariableInitializer()?.Value ?? o;
	}
	/// The expression a condition of the mod's own comes down to.
	IOperation Behind(IOperation o, int deep = 0)
	{
		o = Bare(o); if (o == null || deep > 8) return o; IOperation Last(IOperation b) => b?.DescendantsAndSelf().OfType<IReturnOperation>().ToList() is { Count: 1 } r ? r[0].ReturnedValue : null;
		switch (o)
		{
			case IInvocationOperation { TargetMethod.Name: "ToDropCondition" } i: return Behind(i.Instance ?? i.Arguments[0].Value, deep + 1); case IDelegateCreationOperation d: return Behind(d.Target, deep + 1); case IAnonymousFunctionOperation f: return Last(f.Body) is { } l ? Behind(l, deep + 1) : o;
			case IMethodReferenceOperation { Method: { DeclaringSyntaxReferences.Length: 1 } named }: return Last(Body(named)) is { } l3 ? Behind(l3, deep + 1) : o;
			case IInvocationOperation { TargetMethod: { IsStatic: true, DeclaringSyntaxReferences.Length: 1 } m } i2: if (i2.Arguments.FirstOrDefault(a => a.Parameter.Type.Name == "Func") is { } fa) return Behind(fa.Value, deep + 1); return Last(Body(m)) is { } l2 ? Behind(l2, deep + 1) : o;
			case IObjectCreationOperation c when c.Arguments.FirstOrDefault(a => a.Parameter.Type.Name == "Func") is { } a: return Behind(a.Value, deep + 1);
			case IMemberReferenceOperation { Member: { IsStatic: true, DeclaringSyntaxReferences.Length: 1 } m } when o.Type?.SpecialType != SpecialType.System_Boolean: { var d = m.DeclaringSyntaxReferences[0].GetSyntax(); Microsoft.CodeAnalysis.SyntaxNode e = d is Microsoft.CodeAnalysis.CSharp.Syntax.VariableDeclaratorSyntax v ? v.Initializer?.Value : d is Microsoft.CodeAnalysis.CSharp.Syntax.PropertyDeclarationSyntax p ? p.ExpressionBody?.Expression ?? p.Initializer?.Value : null; return e != null && Model(e.SyntaxTree).GetOperation(e) is { } first ? Behind(first, deep + 1) : o; }
		}
		return o;
	}
	/// What a condition says, in the words of `drops.toml`; null: the port has none, "": never here, "always".
	string Condition(IOperation o)
	{
		o = Behind(o); if (o.ConstantValue is { HasValue: true, Value: bool so }) return so ? "always" : ""; if (o is IBinaryOperation { OperatorKind: BinaryOperatorKind.ConditionalOr } or) { string a = Condition(or.LeftOperand), b = Condition(or.RightOperand); return a == "" ? b : b == "" ? a : a == "always" || b == "always" ? "always" : a == "master" || a != null && a.EndsWith(":revenge") ? b ?? a : b == "master" || b != null && b.EndsWith(":revenge") ? a : null; }
		if (o is IMemberReferenceOperation { Member: var m0 } && Saved(m0) is { } mark && mark.Of == "world") return "after:" + Name + ":" + mark.Name;
		string n = o switch { IMemberReferenceOperation m => m.Member.Name, IObjectCreationOperation c => c.Type.Name, IInvocationOperation i => i.TargetMethod.Name, _ => null };
		string plain = n switch { "IsExpert" or "IsExpertMode" or "expertMode" or "InExpertMode" => "expert", "NotExpert" or "InClassicMode" => "not_expert", "IsMasterMode" or "masterMode" or "InMasterMode" => "master", "IsHardmode" or "hardMode" or "Hardmode" => "hardmode", "IsPreHardmode" or "PreHardmode" => "before_hardmode", "DownedPlantera" or "downedPlantBoss" => "after_plantera", "getGoodWorld" or "zenithWorld" or "ZenithWorld" or "ForTheWorthy" or "remixWorld" => "", _ => null };
		if (plain != null || asking == null) return plain; if (o.Type?.SpecialType != SpecialType.System_Boolean || o.DescendantsAndSelf().Any(x => x is IParameterReferenceOperation or ILocalReferenceOperation)) return null;
		string key = Short(o.Syntax); int at = asked1.FindIndex(x => x.Key == key); if (at < 0) { at = asked1.Count; asked1.Add((key, o, asking)); } return "asks:" + at;
	}

	// ---- What is kept in a save

	Dictionary<ISymbol, (string Of, string Name)> saves;
	/// A plain variable that `SaveWorldData` or `SaveData` writes down: a mark of the world or a value of the player, which the port keeps in its saves.
	(string Of, string Name)? Saved(ISymbol s)
	{
		if (saves == null)
		{
			saves = new(SymbolEqualityComparer.Default);
			foreach (var t in things.Where(t => Kind(t) is "ModSystem" or "ModPlayer"))
			{
				bool world = Kind(t) == "ModSystem"; if (Own(t, world ? "SaveWorldData" : "SaveData") is not { } m || Body(m) is not { } b) continue;
				foreach (var r in b.DescendantsAndSelf().OfType<IMemberReferenceOperation>())
				{
					var v = r.Member; if (v is IPropertySymbol p && !Auto(p)) { if (p.GetMethod == null || Body(p.GetMethod)?.DescendantsAndSelf().OfType<IFieldReferenceOperation>().ToList() is not { Count: 1 } f) continue; saves[p] = (world ? "world" : "player", Snake(f[0].Field.Name.TrimStart('_'))); v = f[0].Field; }
					if (v is not (IFieldSymbol { IsConst: false } or IPropertySymbol) || v.DeclaringSyntaxReferences.Length == 0 || world != v.IsStatic || TypeOf(v).SpecialType is not (SpecialType.System_Boolean or SpecialType.System_Int32) || settings.ContainsKey(v)) continue; saves[v] = (world ? "world" : "player", Snake(v.Name.TrimStart('_')));
				}
			}
		}
		return saves.TryGetValue(s, out var found) ? found : null;
	}
	Place SavedPlace(IOperation o)
	{
		if (o is not IMemberReferenceOperation r || r.Member is IPropertySymbol p && !Auto(p) || Saved(r.Member) is not { } k) return null; bool flag = r.Type.SpecialType == SpecialType.System_Boolean; bool reading = inside?.Name is "OnWorldLoad" or "OnWorldUnload" or "ClearWorld" or "Initialize" or "LoadWorldData" or "LoadData"; string n = Table.Text(k.Name);
		if (k.Of == "world") return new("", flag ? $"(marked({n}) != 0)" : $"marked({n})", v => reading ? $"let _ = {v};" : $"set_marked({n}, ({v}) as i32);"); return new($"let e_ = {E(r.Instance)};", flag ? $"(e_.value({n}) != 0)" : $"e_.value({n})", v => reading ? $"let _ = {v};" : $"e_.set_value({n}, ({v}) as i32);");
	}
	/// What drops wait for and only the mod's code can say, by number (`world_holds`).
	readonly List<(string Key, IOperation What, IMethodSymbol In)> asked1 = new(); IMethodSymbol asking;
	void Asked(Action<string, string> put)
	{
		if (asked1.Count == 0) return; var arms = new StringBuilder();
		for (int n = 0; n < asked1.Count; n++)
		{
			var (was, at, self0) = (now, inside, self); var needs = now = new Made(); inside = asked1[n].In; self = null; string line = "false";
			try { string text = E(asked1[n].What); if (!needs.Needs.All(Good)) throw new Unknown(asked1[n].What, "it needs something that could not be translated"); line = text; }
			catch (Unknown e) { Report.Miss(Where(asked1[n].In), "something that never falls: " + e.Message); } finally { (now, inside, self) = (was, at, self0); }
			arms.Append($"{n} => {line},\n");
		}
		put("world_holds(n: i32) -> i32", $"#[allow(unused_parens)]\nlet so: bool = match n {{\n{arms}_ => false,\n}};\nso as i32");
	}
	/// The rules of a creature or a bag, each item as a drop of `npc`; what cannot be said is reported.
	void Loot(INamedTypeSymbol t, IMethodSymbol m, string npc, string whenAll)
	{
		asking = m;
		var locals = new Dictionary<ILocalSymbol, Rule>(SymbolEqualityComparer.Default); string head = Name + ":" + npc;
		void Put(IOperation at, object item, Rule r, (long A, long B)? often, object low, object high, string when = null)
		{
			string of = item == null ? null : Vanilla("ItemID", item); if (r.Never) return; when ??= r.When; if (whenAll != null) { if (when is "not_expert") return; when = whenAll; } if (often == null || of == null || low == null || high == null) { Report.Miss(Where(m), "this drop is not translated yet: " + Short(at.Syntax)); return; }
			var o = new Table { ["npc"] = head, ["item"] = of, ["chance"] = new Plain($"[{Math.Min(often.Value.A * r.Of, often.Value.B * r.Out)}, {often.Value.B * r.Out}]"), ["stack"] = new Plain($"[{low}, {Math.Max(Convert.ToInt64(low), Convert.ToInt64(high))}]") }; if (when != null) o["when"] = when; Add("drops.toml", "drop", o); Report.Did("drops");
		}
		Rule Lost(IOperation o, string why) { Report.Miss(Where(m), "a drop with a condition the port does not know: " + why); return new(null, 1, 1, true); }
		Rule Do(IOperation o, Rule r)
		{
			o = Bare(o); if (o is ILocalReferenceOperation l) return locals.GetValueOrDefault(l.Local) ?? r; if (o is IParameterReferenceOperation or null) return r;
			if (o is IObjectCreationOperation c) { if (c.Type.Name is "LeadingConditionRule" && c.Arguments.Length > 0) { string w = Condition(c.Arguments[0].Value); return w == null ? Lost(o, Short(c.Arguments[0].Syntax)) : new(w is "" or "always" ? r.When : w, r.Of, r.Out, r.Never || w == ""); } Report.Miss(Where(m), "this drop is not translated yet: " + Short(o.Syntax)); return r; }
			if (o is not IInvocationOperation i) { Report.Miss(Where(m), "this drop is not translated yet: " + Short(o.Syntax)); return r; }
			var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToList(); string f = i.TargetMethod.Name; var generic = i.TargetMethod.TypeArguments.Length == 1 ? Key(i.TargetMethod.TypeArguments[0]) is { } k ? new Named(k) : null : null; bool helper = a.Count > 0 && (i.TargetMethod.IsExtensionMethod || i.TargetMethod.ReducedFrom != null) && i.Instance == null; var on = i.Instance ?? (helper ? a[0] : null); if (helper) a.RemoveAt(0);
			switch (f)
			{
				case "DefineNormalOnlyDropSet": return new("not_expert", r.Of, r.Out); case "DefineConditionalDropSet": { string w = Condition(a[0]); return w == null ? Lost(o, Short(a[0].Syntax)) : new(w is "" or "always" ? null : w, r.Of, r.Out, w == ""); }
				case "AddIf" or "AddConditionalPerPlayer": { string w = Condition(a[0]); if (w == null) { Lost(o, Short(a[0].Syntax)); return r; } r = new(w is "" or "always" ? r.When : w, r.Of, r.Out, w == ""); a.RemoveAt(0); a.RemoveAll(x => x.Type?.SpecialType is SpecialType.System_Boolean or SpecialType.System_String); Put(o, Value(a[0]), r, a.Count > 1 ? Often(a[1]) : (1, 1), a.Count > 2 ? Value(a[2]) : 1, a.Count > 3 ? Value(a[3]) : 1); return r; }
			}
			if (f is "Add" or "OnSuccess" or "OnFailedRoll" or "AddFail" or "AddNormalOnly" or "Register") { var to = on == null ? r : Do(on, r); if (f is "OnFailedRoll" or "AddFail") { Report.Note(Where(m), "what falls instead of something else falls by itself"); } if (f == "AddNormalOnly") to = to with { When = "not_expert" }; if (a[0].Type?.SpecialType != SpecialType.System_Int32) { Do(a[0], to); return to; } a.RemoveAll(x => x.Type?.SpecialType == SpecialType.System_Boolean); Put(o, Value(a[0]), to, a.Count > 1 ? Often(a[1]) : (1, 1), a.Count > 2 ? Value(a[2]) : 1, a.Count > 3 ? Value(a[3]) : 1); return to; }
			if (generic != null) { switch (f) { case "Common" or "NotScalingWithLuck" or "PerPlayer": Put(o, generic, r, a.Count > 0 ? Often(a[0]) : (1, 1), a.Count > 1 ? Value(a[1]) : 1, a.Count > 2 ? Value(a[2]) : 1); return r; } }
			object V(int n, object none) => n < a.Count ? a[n].ConstantValue is { HasValue: true, Value: null } ? none : Value(a[n]) : none;
			IEnumerable<IOperation> List() => a.Select(FromLocal).SelectMany(x => Bare(x) is IArrayCreationOperation { Initializer: { } z } ? z.ElementValues.AsEnumerable() : Array.Empty<IOperation>());
			switch (f)
			{
				case "Common" or "NotScalingWithLuck" or "PerPlayer" or "Food" or "DropIfMaster": Put(o, V(0, null), r, a.Count > 1 ? Often(a[1]) : (1, 1), V(2, 1), V(3, 1)); return new(r.When, r.Of * (a.Count > 1 ? Often(a[1])?.Item1 ?? 1 : 1), r.Out * (a.Count > 1 ? Often(a[1])?.Item2 ?? 1 : 1), r.Never);
				case "ByCondition": { string w = Condition(a[0]); if (w == null) Lost(o, Short(a[0].Syntax)); else if (w != "") Put(o, V(1, null), r, Often(a.Count > 2 ? a[2] : a[1]) is { } q && a.Count > 2 ? q : (1, 1), V(3, 1), V(4, 1), w == "always" ? r.When : w); return r; }
				case "NormalvsExpert" or "NormalVsExpert": Put(o, V(0, null), r, Often(a[1]), 1, 1, "not_expert"); Put(o, V(0, null), r, Often(a[2]), 1, 1, "expert"); return r;
				case "NormalVsExpertQuantity" when a.Count >= 6: Put(o, V(0, null), r, Often(a[1]), V(2, 1), V(3, 1), "not_expert"); Put(o, V(0, null), r, Often(a[1]), V(4, 1), V(5, 1), "expert"); return r;
				case "MasterModeCommonDrop": Put(o, V(0, null), r, (1, 1), 1, 1, "master"); return r; case "MasterModeDropOnAllPlayers": Put(o, V(0, null), r, a.Count > 1 ? Often(a[1]) : (1, 1), 1, 1, "master"); return r;
				case "BossBag" or "BossBagByCondition": { var bag = things.FirstOrDefault(x => Kind(x) == "ModItem" && Value(a[^1]) is Named b && Name + ":" + Names[x] == b.Key); if (bag != null && Own(bag, "ModifyItemLoot") is { } inside2 && whenAll == null) { inFile.Add(inside2); Report.Note(Where(m), "what is in the treasure bag falls by itself in expert mode"); Loot(bag, inside2, npc, "expert"); } else Put(o, V(a.Count - 1, null), r, (1, 1), 1, 1, "expert"); return r; }
				case "CalamityStyle" or "OneFromOptions" or "OneFromOptionsNotScalingWithLuck" or "FewFromOptions" or "AlwaysAtleastOneSuccess" when List().Any(): { var all = List().ToList(); var often = Often(a.FirstOrDefault(x => Bare(x) is not IArrayCreationOperation) ?? a[0]); if (f.StartsWith("OneFrom") && often is { } q) often = (q.Item1, q.Item2 * all.Count); Report.Note(Where(m), "several things of which one falls: each falls by itself, as often as before"); foreach (var x in all) Put(x, Value(x), r, often, 1, 1); return r; }
			}
			Report.Miss(Where(m), "this drop is not translated yet: " + Short(o.Syntax)); return r;
		}
		foreach (var s in Statements(Body(m)))
			if (s is IVariableDeclarationGroupOperation g) foreach (var d in g.Declarations.SelectMany(x => x.Declarators)) { if (d.GetVariableInitializer() is { } v && (Bare(v.Value).Type?.Name.Contains("Rule") == true || Bare(v.Value).Type?.AllInterfaces.Any(x => x.Name == "IItemDropRule") == true)) locals[d.Symbol] = Do(v.Value, new(null, 1, 1)); }
			else if (s is IExpressionStatementOperation e) Do(e.Operation, new(null, 1, 1)); else if (s is not (IReturnOperation or IEmptyOperation)) Report.Miss(Where(m), "this drop is not translated yet: " + Short(s.Syntax));
	}
}
