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
				if (a.Target is IMemberReferenceOperation { Instance: IMemberReferenceOperation { Member.Name: "newAlternate" }, Member.Name: "AnchorBottom" } && a.Value.Syntax.ToString().EndsWith("AnchorData.Empty")) { b.Is["floats"] = true; continue; }
				var v = V(a.Value); string n = a.Target switch { IArrayElementReferenceOperation { ArrayReference: IMemberReferenceOperation f } => f.Member.Name, IMemberReferenceOperation f => f.Member.Name, _ => null }; if (n == null || v == null) continue;
				if (a.Target is IMemberReferenceOperation { Instance: IMemberReferenceOperation { Member.Name: "newTile" } }) { if (n == "Width") b.W = Convert.ToInt32(v); if (n == "Height") b.H = Convert.ToInt32(v); if (n is "StyleMultiplier" or "StyleHorizontal" or "UsesCustomCanPlace") b.Is[n] = v; } else if (v is not Named || n is "DustType" or "HitSound") b.Is[n] = v;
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
		bool Is(string n) => b.Is.GetValueOrDefault(n) is true; bool own = false; string name = Names[t], like = b.As;
		// `Texture => $"Terraria/Images/Tiles_{26}"`: it looks like that one of vanilla, and stands as it does.
		string seen0 = t.GetMembers("Texture").OfType<IPropertySymbol>().FirstOrDefault()?.DeclaringSyntaxReferences.FirstOrDefault()?.GetSyntax().ToString() is { } looks && Regex.Match(looks, @"""Terraria/Images/Tiles_\{?(\d+)\}?""") is { Success: true } of0 ? of0.Groups[1].Value : null; if (seen0 != null && Is("tileFrameImportant")) like = seen0; if (b.Shape != null && Shapes.TryGetValue(b.Shape, out var size)) { b.W ??= size.W; b.H ??= size.H; }
		if (Is("tileFrameImportant")) plans[t] = (b.W ?? 1, b.H ?? 1);
		if (like == null && Is("BasicChest")) like = "Containers"; if (like == null && b.Shape == "StyleTorch") like = "Torches"; if (like == null && Is("tileFrameImportant") && b.Shape == "Style1x2Top") like = (b.H ?? 2) switch { 3 => "Banners", 2 => "HangingLanterns", _ => null }; if (like == null && Is("tileFrameImportant")) { like = b.Shape == "Style3x3Wall" ? "Painting3X3" : Is("tileSolidTop") && (b.W, b.H) == (3, 2) ? "Tables" : BySize.GetValueOrDefault((b.W ?? 1, b.H ?? 1)); if (like == null) { like = "PlantDetritus3x2Echo"; own = true; } }
		if (like == null && !Is("tileSolid") && !Is("tileFrameImportant")) { if (t.Name.Contains("Vine") || t.Name.Contains("Hanging")) like = "Vines"; else if (t.Name.Contains("Living") && t.Name.Contains("Fire")) like = "LivingFire"; if (like != null) Report.Note(t.Name, "a tile that stands as vanilla's " + like); }
		// It has a plan of one tile, asks nothing of what is around it, and the mod lays its picture out.
		if (like == null && !Is("tileSolid") && Is("UsesCustomCanPlace") && (b.W ?? 1, b.H ?? 1) == (1, 1) && Own(t, "TileFrame") != null && RunsBoth) { like = BySize[(1, 1)]; b.Is["floats"] = true; }
		if (like == null) { if (!Is("tileSolid")) { Report.Miss(t.Name, "a tile that is not solid and no furniture (grass, vines)"); Gone.Add("tile:" + name); return; } like = Is("Ore") || Is("tileSpelunker") ? "Cobalt" : Is("Falling") ? "Sand" : Is("tileBrick") || !Is("tileMergeDirt") ? "GrayBrick" : "Stone"; }
		var o = new Table { ["name"] = name, ["like"] = like }; if (Is("floats")) o["floating"] = true; if (Is("tileSolidTop") && like != "Tables") o["stand_on"] = true; if (Is("StyleHorizontal") && b.Is.GetValueOrDefault("StyleMultiplier") is int or long && Convert.ToInt32(b.Is["StyleMultiplier"]) is > 1 and <= 100 and var many) o["style_frames"] = many; if (own) o["size"] = new Plain($"[{b.W ?? 1}, {b.H ?? 1}]"); o["title"] = Text(t, "Tiles", "MapEntry") is { Length: > 0 } s ? Media.Plain(s) : Text(t, "Tiles", "DisplayName") is { Length: > 0 } s2 ? Media.Plain(s2) : Regex.Replace(Regex.Replace(t.Name, "(Tile|Placed)$", ""), "([a-z0-9])([A-Z])", "$1 $2");
		if (seen0 != null && like == seen0) Report.Note(t.Name, "it has the picture of vanilla's tile " + seen0); else if (Picture(t, name + "_tile") == null) { Report.Miss(t.Name, "a tile without a picture of its own"); Gone.Add("tile:" + name); return; }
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
	/// What a local variable that is written once begins with.
	static IOperation FromLocal(IOperation o)
	{
		if (Bare(o) is not ILocalReferenceOperation l) return o; IOperation top = o; while (top.Parent != null) top = top.Parent;
		return top.DescendantsAndSelf().OfType<IVariableDeclaratorOperation>().FirstOrDefault(d => SymbolEqualityComparer.Default.Equals(d.Symbol, l.Local))?.GetVariableInitializer()?.Value ?? o;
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
	/// What drops wait for and only the mod's code can say, by number (`world_drops`).
	readonly List<(string Key, List<Term> What, IMethodSymbol In)> asked1 = new(); IMethodSymbol asking;
	void Asked(Action<string, string> put)
	{
		if (asked1.Count == 0) return; var arms = new StringBuilder();
		for (int n = 0; n < asked1.Count; n++)
		{
			var (was, at, self0) = (now, inside, self); var needs = now = new Made(); inside = asked1[n].In; self = null; string line = "false";
			try { string text = Answer(asked1[n].What); if (!needs.Needs.All(Good)) throw new Unknown(null, "it needs something that could not be translated"); line = text; }
			catch (Unknown e) { Report.Miss(Where(asked1[n].In), "something that never falls: " + e.Message); } finally { (now, inside, self) = (was, at, self0); }
			arms.Append($"{n} => {line},\n");
		}
		put("world_drops(n: i32, npc_: i32, player_: i32) -> i32", $"#[allow(unused_parens, unused_variables, unused_mut)]\nlet so: bool = match n {{\n{arms}_ => false,\n}};\nso as i32");
	}
}
