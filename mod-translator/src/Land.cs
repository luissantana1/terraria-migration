// Biomes, mounts, words (prefixes) and townspeople: what of them stands in the files of the port, and what its code asks about them.
using System; using System.Collections.Generic; using System.Globalization; using System.Linq; using System.Text;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	static readonly HashSet<string> LandKinds = new() { "ModBiome", "ModMount", "ModPrefix" };
	/// Lines of `player_around`: what is set to nothing, what is counted, and in which biomes he is, in the order of tModLoader.
	readonly List<string>[] around = { new(), new(), new() };

	// ---- What can be said beforehand

	/// Where the texts of a class stand, without the name of the text.
	string TextsOf(INamedTypeSymbol t)
	{
		string group = Kind(t) switch { "ModNPC" => "NPCs", "ModItem" => "Items", "ModProjectile" => "Projectiles", "ModBuff" => "Buffs", "ModTile" or "ModPylon" => "Tiles", "ModPrefix" => "Prefixes", "ModBiome" => "Biomes", "ModPlayer" => "Players", "ModSystem" => "Systems", var k => k?[3..] + "s" };
		for (var c = t; c != null && c.DeclaringSyntaxReferences.Length > 0; c = c.BaseType) if (c.GetMembers("LocalizationCategory").OfType<IPropertySymbol>().FirstOrDefault() is { } p) { if (Only(p.GetMethod) is { } e && Told(e, null, 1) is string own) group = own; break; }
		return $"Mods.{Mod.Name}.{group}.{t.Name}.";
	}
	/// A text of the mod or of vanilla, with those it names in it.
	string Worded(string key, int depth = 0)
	{
		if (key == null || depth > 8 || !texts.TryGetValue(key, out string s) && !Vanillas().TryGetValue(key, out s)) return null;
		return System.Text.RegularExpressions.Regex.Replace(s, @"\{\$([\w.]+)[^}]*\}", m => Worded(m.Groups[1].Value, depth + 1) ?? "");
	}
	/// What a method that does nothing but answer gives back.
	IOperation Only(IMethodSymbol m) => m?.DeclaringSyntaxReferences.Length == 1 && Body(m)?.DescendantsAndSelf().OfType<IReturnOperation>().ToList() is { Count: 1 } r && Statements(Body(m)).Count() == 1 ? r[0].ReturnedValue : null;
	static string Shown(object v, string how = null) => v is double or float ? Math.Round(Convert.ToDouble(v), 4).ToString(how ?? "0.####", CultureInfo.InvariantCulture) : v is IFormattable f ? f.ToString(how, CultureInfo.InvariantCulture) : v?.ToString() ?? "";
	/// A value worked out from fixed ones; `with`: what is in the variables. A list is an `object[]`.
	object Told(IOperation o, Dictionary<ISymbol, object> with = null, int depth = 0)
	{
		if (o == null || depth > 16) return null; if (o.ConstantValue is { HasValue: true, Value: { } fixed1 }) return fixed1; bool cut = o is IConversionOperation { Type.SpecialType: SpecialType.System_Int32 }; o = Bare(o); object T(IOperation x) => Told(x, with, depth + 1);
		if (cut && T(o) is double or float) return (long)Math.Truncate(Convert.ToDouble(T(o))); if (o.ConstantValue is { HasValue: true, Value: { } fixed2 }) return fixed2; static bool Num(object x) => x is not (null or string or bool or Named or object[]);
		switch (o)
		{
			case ILocalReferenceOperation l: return with?.GetValueOrDefault(l.Local); case IParameterReferenceOperation p: return with?.GetValueOrDefault(p.Parameter);
			case IConditionalOperation { WhenFalse: { } no } c: return T(c.Condition) is bool b1 ? T(b1 ? c.WhenTrue : no) : null;
			case IUnaryOperation u: return T(u.Operand) switch { bool b2 when u.OperatorKind == UnaryOperatorKind.Not => !b2, { } n when Num(n) && u.OperatorKind == UnaryOperatorKind.Minus => n is double or float ? -Convert.ToDouble(n) : (object)-Convert.ToInt64(n), _ => null };
			case IBinaryOperation b:
			{
				object l = T(b.LeftOperand), r = T(b.RightOperand); var k = b.OperatorKind;
				if (k == BinaryOperatorKind.ConditionalAnd) return l is false || r is false ? false : l is true && r is true ? true : null; if (k == BinaryOperatorKind.ConditionalOr) return l is true || r is true ? true : l is false && r is false ? false : null;
				if (l == null || r == null) return null; if (k == BinaryOperatorKind.Add && b.Type.SpecialType == SpecialType.System_String) return Shown(l) + Shown(r); if (!Num(l) || !Num(r)) return null;
				double x = Convert.ToDouble(l), y = Convert.ToDouble(r); bool parts = l is double or float || r is double or float;
				object v = k switch { BinaryOperatorKind.Add => x + y, BinaryOperatorKind.Subtract => x - y, BinaryOperatorKind.Multiply => x * y, BinaryOperatorKind.Divide when y != 0 => parts ? x / y : Math.Truncate(x / y), BinaryOperatorKind.Remainder when y != 0 => x % y, BinaryOperatorKind.LessThan => x < y, BinaryOperatorKind.LessThanOrEqual => x <= y, BinaryOperatorKind.GreaterThan => x > y, BinaryOperatorKind.GreaterThanOrEqual => x >= y, BinaryOperatorKind.Equals => x == y, BinaryOperatorKind.NotEquals => x != y, _ => null };
				return v is double d && !parts ? (long)d : v;
			}
			case IInterpolatedStringOperation s: { var all = new StringBuilder(); foreach (var p in s.Parts) if (p is IInterpolatedStringTextOperation t) all.Append(t.Text.ConstantValue.Value); else if (p is IInterpolationOperation i && T(i.Expression) is { } v) all.Append(Shown(v, i.FormatString?.ConstantValue.Value as string)); else return null; return all.ToString(); }
			case IArrayCreationOperation a: return a.Initializer is { } z ? z.ElementValues.Select(T).ToArray() : a.DimensionSizes.Length == 1 && T(a.DimensionSizes[0]) is { } many && Num(many) && Convert.ToInt64(many) is >= 0 and <= 4096 and var size ? Enumerable.Repeat((object)0L, (int)size).ToArray() : null;
			case IPropertyReferenceOperation { Property.Name: "Length", Instance: { } list } when T(list) is object[] of: return (long)of.Length;
			case IArrayElementReferenceOperation { Indices.Length: 1 } e when T(e.ArrayReference) is object[] from && T(e.Indices[0]) is { } at && Num(at) && Convert.ToInt64(at) is var n1 && n1 >= 0 && n1 < from.Length: return from[n1];
			case IMemberReferenceOperation { Instance: IPropertyReferenceOperation { Property.Name: "MountData" } } mine: return saying?.GetValueOrDefault(mine.Member.Name);
			case IPropertyReferenceOperation { Property: { DeclaringSyntaxReferences.Length: 1 } own } q:
				if (!own.IsStatic && Bare(q.Instance) is IInstanceReferenceOperation && concrete != null) for (var c2 = concrete; c2 != null; c2 = c2.BaseType) if (c2.GetMembers(own.Name).OfType<IPropertySymbol>().FirstOrDefault() is { } nearer) { own = nearer; break; }
				return Only(own.GetMethod) is { } answer ? Told(answer, null, depth + 1) : First(own) is { } begins1 && own.SetMethod == null ? Told(begins1, null, depth + 1) : null;
			case IFieldReferenceOperation { Field: { DeclaringSyntaxReferences.Length: 1 } f } when First(f) is { } begins2 && f.IsStatic: return Told(begins2, null, depth + 1);
			case IInvocationOperation i:
			{
				var m = i.TargetMethod.ReducedFrom ?? i.TargetMethod; var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToArray(); string name = m.ContainingType.Name + "." + m.Name;
				switch (name)
				{
					case "Language.GetText" or "Language.GetTextValue" or "Language.GetOrRegister": { if (T(a[0]) is not string key || Worded(key) is not { } said) return null; return a.Length > 1 && T(a[1]) is object[] with1 ? Filled(said, with1) : said; }
					case "ILocalizedModTypeExtensions.GetLocalizedValue" or "ILocalizedModTypeExtensions.GetLocalization": return T(a[1]) is string end && concrete != null ? Worded(TextsOf(concrete) + end) : null;
					case "LocalizedText.Format" or "LocalizedText.WithFormatArgs": return T(i.Instance) is string words && T(a[0]) is object[] w ? Filled(words, w) : null;
					case "Enumerable.Repeat": return T(a[0]) is { } one && T(a[1]) is { } times && Num(times) ? Enumerable.Repeat(one, (int)Math.Clamp(Convert.ToInt64(times), 0, 4096)).ToArray() : null;
					case "Enumerable.ToArray" or "Enumerable.ToList": return T(a[0]);
				}
				if (m.Name == "ToString" && i.Instance != null) return T(i.Instance) is { } shown ? Shown(shown, a.Length > 0 ? T(a[0]) as string : null) : null;
				if (m.IsStatic && Only(m) is { } back) { var args = new Dictionary<ISymbol, object>(SymbolEqualityComparer.Default); for (int n = 0; n < a.Length; n++) args[m.Parameters[n]] = T(a[n]); return Told(back, args, depth + 1); }
				break;
			}
		}
		return Value(o);
	}
	static string Filled(string s, object[] with) { if (with.Contains(null)) return null; for (int n = 0; n < with.Length; n++) s = s.Replace("{" + n + "}", Shown(with[n])); return s; }
	/// What a method puts into its `ref` parameters, by their names.
	Dictionary<string, object> Given(IMethodSymbol m)
	{
		var all = new Dictionary<string, object>(); if (m == null || Body(m) is not { } b) return all; inFile.Add(m); var with = new Dictionary<ISymbol, object>(SymbolEqualityComparer.Default);
		foreach (var s in Statements(b))
		{
			if (s is IReturnOperation { ReturnedValue: null } or IEmptyOperation) continue;
			if (s is IVariableDeclarationGroupOperation d) { foreach (var v in d.Declarations.SelectMany(x => x.Declarators)) with[v.Symbol] = Told(v.GetVariableInitializer()?.Value, with); continue; }
			var e = s is IExpressionStatementOperation x1 ? Bare(x1.Operation) : null; object v1 = e is IAssignmentOperation { Target: IParameterReferenceOperation } a ? Told(a.Value, with) : null;
			if (v1 != null && e is ICompoundAssignmentOperation c && c.OperatorKind == BinaryOperatorKind.Multiply && v1 is not (string or bool or Named)) v1 = Convert.ToDouble(all.GetValueOrDefault(((IParameterReferenceOperation)c.Target).Parameter.Name) ?? 1.0) * Convert.ToDouble(v1); else if (e is ICompoundAssignmentOperation) v1 = null;
			if (v1 == null) Report.Miss(Where(m), "not a fixed value: " + Short(s.Syntax)); else all[((IParameterReferenceOperation)((IAssignmentOperation)e).Target).Parameter.Name] = v1;
		}
		return all;
	}

	// ---- Biomes

	void Biome(INamedTypeSymbol t)
	{
		Add("biomes.toml", "biome", new Table { ["name"] = Names[t], ["code"] = true }); Report.Did("biomes");
		if (new[] { "get_Music", "get_WaterStyle", "get_SurfaceBackgroundStyle", "get_UndergroundBackgroundStyle" }.Where(p => Own(t, p) != null).Select(p => p[4..]).ToList() is { Count: > 0 } lost) Report.Miss(t.Name, "the game has no place for its " + string.Join(", ", lost));
	}

	// ---- Mounts

	static readonly Dictionary<string, string> MountValues = new() { ["runSpeed"] = "run_speed", ["dashSpeed"] = "dash_speed", ["swimSpeed"] = "swim_speed", ["acceleration"] = "acceleration", ["jumpSpeed"] = "jump_speed", ["jumpHeight"] = "jump_height", ["fallDamage"] = "fall_damage", ["extraFall"] = "extra_fall", ["flightTimeMax"] = "flight_time",
		["constantJump"] = "constant_jump", ["usesHover"] = "hovers", ["blockExtraJumps"] = "no_extra_jumps", ["totalFrames"] = "frames", ["xOffset"] = "x_offset", ["yOffset"] = "y_offset", ["playerXOffset"] = "rider_x_offset", ["playerHeadOffset"] = "head_offset", ["heightBoost"] = "height", ["bodyFrame"] = "body_frame", ["playerYOffsets"] = "rider_offsets",
		["idleFrameLoop"] = "idle_loop", ["spawnDust"] = "dust", ["spawnDustNoGravity"] = "dust_floats", ["emitsLight"] = "shines", ["fatigueMax"] = "fatigue", ["abilityCooldown"] = "ability_cooldown", ["abilityChargeMax"] = "ability_charge", ["abilityDuration"] = "ability_duration", ["buff"] = "buff" };
	static readonly (string, string)[] MountMoves = { ("standing", "standing"), ("running", "running"), ("inAir", "in_air"), ("flying", "flying"), ("idle", "idle"), ("swim", "swimming"), ("dashing", "dashing") };
	readonly Dictionary<INamedTypeSymbol, Dictionary<string, object>> mountsSay = new(SymbolEqualityComparer.Default);
	static readonly Dictionary<string, string> MountLayers = new[] { "back", "front" }.SelectMany(p => new[] { ("", ""), ("Extra", "_extra"), ("Glow", "_glow"), ("ExtraGlow", "_extra_glow") }.Select(e => (p + "Texture" + e.Item1, p + e.Item2))).ToDictionary(x => x.Item1, x => x.Item2);
	void Mount(INamedTypeSymbol t)
	{
		concrete = t; string name = Names[t]; var v = mountsSay[t] = saying = new(); var with = new Dictionary<ISymbol, object>(SymbolEqualityComparer.Default); int steps = 0; var m = Own(t, "SetStaticDefaults");
		void Lost(IOperation s) => Report.Miss(Where(m), "not a fixed value: " + Short(s.Syntax));
		// It is run here, with loops that fill the list of offsets.
		void Do(IOperation s)
		{
			if (++steps > 20_000) throw new Unknown(s, "a loop without an end");
			switch (s)
			{
				case null or IEmptyOperation or IReturnOperation or IBranchOperation: return; case IBlockOperation b: foreach (var x in b.Operations) Do(x); return;
				case IVariableDeclarationGroupOperation d: foreach (var x in d.Declarations.SelectMany(y => y.Declarators)) with[x.Symbol] = Told(x.GetVariableInitializer()?.Value, with); return;
				case IConditionalOperation c: if (Told(c.Condition, with) is bool so) Do(so ? c.WhenTrue : c.WhenFalse); else if (c.Condition.Syntax.ToString() is "!Main.dedServ" or "Main.netMode != 2") Do(c.WhenTrue); else Lost(s); return;
				case IForLoopOperation f: foreach (var x in f.Before) Do(x); while (Told(f.Condition, with) is true) { Do(f.Body); foreach (var x in f.AtLoopBottom) Do(x); } return;
				case ISwitchOperation w:
				{
					object on = Told(w.Value, with); if (on == null) { Lost(s); return; } bool Fits1(ICaseClauseOperation c) => c is ISingleValueCaseClauseOperation { Value: { } cv } && Told(cv, with) is { } k && Convert.ToDouble(k) == Convert.ToDouble(on);
					var one = w.Cases.FirstOrDefault(c => c.Clauses.Any(Fits1)) ?? w.Cases.FirstOrDefault(c => c.Clauses.Any(x => x is IDefaultCaseClauseOperation)); foreach (var x in one?.Body.AsEnumerable() ?? Array.Empty<IOperation>()) Do(x); return;
				}
				case IExpressionStatementOperation { Operation: var e0 }:
				{
					var e = Bare(e0);
					if (e is IIncrementOrDecrementOperation { Target: ILocalReferenceOperation i } u) { with[i.Local] = Convert.ToInt64(with.GetValueOrDefault(i.Local) ?? 0L) + (u.Kind == OperationKind.Increment ? 1 : -1); return; }
					if (e is IInvocationOperation { TargetMethod.Name: "SetAsMinecart" } cart) { v["like"] = "Minecart"; v["buff"] = Value(cart.Arguments.First(a => a.Parameter.Ordinal == 1).Value); return; }
					if (e is ISimpleAssignmentOperation a)
					{
						object to = Told(a.Value, with);
						switch (a.Target)
						{
							case ILocalReferenceOperation l: with[l.Local] = to; return;
							case IArrayElementReferenceOperation { Indices.Length: 1 } el when to != null && Told(el.ArrayReference, with) is object[] list && Told(el.Indices[0], with) is { } at && Convert.ToInt64(at) is var n && n >= 0 && n < list.Length: list[n] = to; return;
							case IMemberReferenceOperation { Instance: IPropertyReferenceOperation { Property.Name: "MountData" }, Member.Name: var into }: if (into is "textureWidth" or "textureHeight") return; if (to != null) { v[into] = to; return; } break;
						}
					}
					// Its pictures by their paths.
					if (e is ISimpleAssignmentOperation { Target: IMemberReferenceOperation { Instance: IPropertyReferenceOperation { Property.Name: "MountData" }, Member.Name: var shown } } p && MountLayers.TryGetValue(shown, out string layer) && p.Value.DescendantsAndSelf().OfType<IInvocationOperation>().FirstOrDefault(i => i.TargetMethod.Name == "Request") is { } asks && Told(asks.Arguments.First(a => a.Parameter.Ordinal == 0).Value, with) is string path) { Picture(t, name + "_mount_" + layer, "", path); return; }
					Lost(s); return;
				}
				default: Lost(s); return;
			}
		}
		if (m != null) Do(Body(m)); var o = new Table { ["name"] = name }; if (v.TryGetValue("like", out object like)) o["like"] = like;
		foreach (var (k, x) in v)
			if (MountValues.TryGetValue(k, out string to)) o[to] = x is object[] each ? new Plain("[" + string.Join(", ", each.Select(Table.Text)) + "]") : k is "flightTimeMax" or "fatigueMax" ? Math.Min(Convert.ToInt64(x), 1_000_000) : x;
			else if (k != "like" && !MountMoves.Any(a => k.StartsWith(a.Item1 + "Frame"))) Report.Miss(Where(m), k + " = " + Table.Text(x) + ": the port has no such value of a mount");
		foreach (var (from, to) in MountMoves) { object[] three = new[] { "Start", "Count", "Delay" }.Select(e => v.GetValueOrDefault(from + "Frame" + e)).ToArray(); if (three.Any(x => x != null)) o[to] = new Plain("[" + string.Join(", ", three.Select(x => Table.Text(x ?? 0L))) + "]"); }
		foreach (string part in new[] { "Back", "Front", "BackExtra", "FrontExtra", "BackGlow", "FrontGlow", "BackExtraGlow", "FrontExtraGlow" }) Picture(t, name + "_mount_" + Snake(part), "_" + part);
		Add("mounts.toml", "mount", o); Report.Did("mounts");
	}

	// ---- Words

	void Prefix(INamedTypeSymbol t)
	{
		concrete = t; string name = Names[t]; var o = new Table { ["name"] = name, ["title"] = Worded(TextsOf(t) + "DisplayName") ?? t.Name }; object One(string p) => Own(t, p) is { } m ? Told(Only(m)) : null;
		// Its tooltip is made by code; mostly from fixed numbers.
		if (Own(t, "GetTooltipLines") is { } tips)
		{
			inFile.Add(tips); var lines = new List<string>(); bool shown = true;
			foreach (var s in Body(tips).DescendantsAndSelf().OfType<IObjectCreationOperation>().Where(c => c.Type.Name == "TooltipLine"))
			{
				for (var p = s.Parent; p != null; p = p.Parent) if (p is IConditionalOperation { WhenTrue: IBlockOperation } c && Told(c.Condition) is bool so) shown = so; if (!shown) continue;
				if (Told(s.Arguments.OrderBy(a => a.Parameter.Ordinal).Last().Value) is string line) lines.Add(line); else Report.Miss(Where(tips), "a line of its text: " + Short(s.Syntax));
			}
			if (lines.Count > 0) o["tooltip"] = Media.Plain(string.Join("\n", lines));
		}
		int kind = Own(t, "get_Category") is { } cat && Only(cat)?.ConstantValue.Value is { } c1 ? Convert.ToInt32(c1) : 0; string category = C.GetTypeByMetadataName("Terraria.ModLoader.PrefixCategory")?.GetMembers().OfType<IFieldSymbol>().FirstOrDefault(f => f.HasConstantValue && Convert.ToInt32(f.ConstantValue) == kind)?.Name;
		var on = category switch { "Melee" => new[] { "sword", "spear" }, "Ranged" => new[] { "gun" }, "Magic" => new[] { "magic" }, "AnyWeapon" => new[] { "weapon" }, "Accessory" => new[] { "accessory" }, _ => Array.Empty<string>() };
		if (Own(t, "CanRoll") is { } can)
		{
			inFile.Add(can);
			if (Body(can).DescendantsAndSelf().OfType<IInvocationOperation>().FirstOrDefault(i => i.TargetMethod.Name == "CountsAsClass" && i.TargetMethod.TypeArguments.Length == 1)?.TargetMethod.TypeArguments[0] is { } of)
			{
				// A kind of the mod's that counts as that one.
				var own = things.Where(x => Kind(x) == "DamageClass" && (SymbolEqualityComparer.Default.Equals(x, of) || x.DeclaringSyntaxReferences.Any(d => d.GetSyntax().DescendantTokens().Any(k => k.Text == of.Name || k.Text + "DamageClass" == of.Name)))).Select(x => Name + ":" + Names[x]).ToArray();
				if (own.Length > 0) on = own;
			}
			else if (Only(can) is { } answer && Told(answer) is false) o["never"] = true;
		}
		if (on.Length == 0) { Report.Miss(t.Name, "a word for the kind " + (category ?? "?")); Gone.Add("prefix:" + name); return; }
		o["for"] = new Plain("[" + string.Join(", ", on.Select(Table.Text)) + "]"); if (Own(t, "RollChance") is { } chance) { inFile.Add(chance); if (One("RollChance") is { } r && r is not (string or bool)) { if (Convert.ToDouble(r) <= 0) o["never"] = true; else if (Convert.ToDouble(r) != 1) Report.Note(t.Name, "how often it comes is as for any other word"); } }
		var keys1 = new Dictionary<string, string> { ["damageMult"] = "damage", ["knockbackMult"] = "knock_back", ["useTimeMult"] = "use_time", ["scaleMult"] = "size", ["shootSpeedMult"] = "shoot_speed", ["manaMult"] = "mana", ["critBonus"] = "crit" };
		foreach (var (k, x) in Given(Own(t, "SetStats"))) if (keys1.TryGetValue(k, out string to)) { if (k == "critBonus" ? Convert.ToInt64(x) != 0 : Convert.ToDouble(x) != 1) o[to] = k == "critBonus" ? (object)Convert.ToInt64(x) : Math.Clamp(Convert.ToDouble(x), 0.05, 20.0); if (k != "critBonus" && Convert.ToDouble(x) < 0.05) Report.Note(t.Name, k + " is a twentieth here, the least there is"); }
		if (Given(Own(t, "ModifyValue")).TryGetValue("valueMult", out object worth) && Convert.ToDouble(worth) is var w && w != 1) o["value"] = Math.Clamp(w, 0.05, 20.0);
		Add("equipment.toml", "prefix", o); Report.Did("words (prefixes)");
	}

	// ---- Townspeople

	static readonly string[] Attacks = { "throw", "shoot", "magic", "swing" };
	void Townsperson(INamedTypeSymbol t, Table o, Dictionary<string, object> s)
	{
		string name = Names[t]; Picture(t, name + "_head", "_Head");
		if (Own(t, "SetNPCNameList") is { } list)
		{
			inFile.Add(list); var names = new List<string>();
			foreach (var x in Body(list).DescendantsAndSelf()) if (x is IInvocationOperation { TargetMethod.Name: "Add", Arguments.Length: 1 } add) { if (Told(add.Arguments[0].Value) is string n) names.Add(n); else Report.Miss(Where(list), "a name: " + Short(add.Syntax)); } else if (x is IArrayInitializerOperation z) names.AddRange(z.ElementValues.Select(e => Told(e)).OfType<string>());
			if (names.Count > 0) o["names"] = new Plain("[" + string.Join(", ", names.Select(n => Table.Text(Media.Plain(n)))) + "]");
		}
		var a = new Table(); if (s.Remove("[AttackType]", out object kind) && Convert.ToInt32(kind) is >= 0 and < 4 and var k) a["kind"] = Attacks[k]; foreach (var (from, to) in new[] { ("AttackTime", "time"), ("AttackAverageChance", "chance"), ("DangerDetectRange", "range") }) if (s.Remove("[" + from + "]", out object often)) a[to] = often;
		var keys1 = new Dictionary<string, string> { ["damage"] = "damage", ["knockback"] = "knock_back", ["cooldown"] = "cooldown", ["randExtraCooldown"] = "more_cooldown", ["projType"] = "shoot", ["attackDelay"] = "delay", ["multiplier"] = "speed", ["gravityCorrection"] = "rise", ["randomOffset"] = "spread" };
		foreach (string m in new[] { "TownNPCAttackStrength", "TownNPCAttackCooldown", "TownNPCAttackProj", "TownNPCAttackProjSpeed" })
			foreach (var (p, x) in Given(Own(t, m))) if (keys1.TryGetValue(p, out string to)) if (to != "shoot") a[to] = x; else if (Vanilla("ProjectileID", x) is { } shot && !Gone.Contains("projectile:" + shot[(shot.IndexOf(':') + 1)..])) a[to] = shot; else Report.Miss(t.Name + "." + m, "what it throws: " + Table.Text(x));
		string line = a.Write("x"); if (line.Contains(" = ")) o["attack"] = new Plain("{ " + string.Join(", ", line.Trim().Split('\n').Skip(1)) + " }");
		// The game has a button for its shop; any other is one of `talks.toml`.
		if (Own(t, "SetChatButtons") is { } buttons && Own(t, "OnChatButtonClicked") is { } clicked)
		{
			inFile.Add(buttons); bool sells = Own(t, "AddShops") != null; var said = new Dictionary<int, string>();
			foreach (var e in Body(buttons).DescendantsAndSelf().OfType<ISimpleAssignmentOperation>()) if (e.Target is IParameterReferenceOperation { Parameter.Ordinal: var n } && Told(e.Value) is string { Length: > 0 } words) said.TryAdd(n, Media.Plain(words)); else if (e.Target is IParameterReferenceOperation) Report.Miss(Where(buttons), "a button: " + Short(e.Syntax));
			foreach (var (n, words) in said) if (n != 0 || !sells) Add("talks.toml", "talk", new Table { ["name"] = $"{name}_{n + 1}", ["npc"] = Name + ":" + name, ["text"] = words });
		}
		if (Own(t, "AddShops") is { } shops) { inFile.Add(shops); Shop(shops, Name + ":" + name); }
	}

	/// What is sold only sometimes: whose shop, the condition of each number, and where it is written.
	readonly SortedDictionary<string, List<(IOperation[] When, IMethodSymbol In)>> unsure = new(StringComparer.Ordinal);
	void Shop(IMethodSymbol m, string whose)
	{
		void Row(IOperation at, string npc, object item, object price, List<IOperation> when)
		{
			string id = item == null ? null : Vanilla("ItemID", item); if (id == null || npc == null) { Report.Miss(Where(m), "something that is sold: " + Short(at.Syntax)); return; } if (id.StartsWith(Name + ":") && Gone.Contains("item:" + id[(Name.Length + 1)..])) return;
			var o = new Table { ["npc"] = npc, ["item"] = id }; if (price != null && Convert.ToInt64(price) > 0) o["price"] = price;
			if (when.Count > 0) { if (!unsure.TryGetValue(npc, out var all)) unsure[npc] = all = new(); o["asks"] = all.Count; all.Add((when.ToArray(), m)); }
			Add("shops.toml", "sell", o); Report.Did("things that are sold");
		}
		IEnumerable<IOperation> When(IOperation o) => Bare(FromLocal(o)) is IArrayCreationOperation { Initializer: { } z } ? z.ElementValues.SelectMany(When) : Bare(o) is IInvocationOperation { TargetMethod: { Name: "Empty", ContainingType.Name: "Array" } } or IArrayCreationOperation ? Array.Empty<IOperation>() : new[] { o };
		void Chain(IOperation o, string npc)
		{
			o = Bare(o); if (o is not IInvocationOperation i) return; Chain(i.Instance ?? i.Arguments.FirstOrDefault(a => a.Parameter.Ordinal == 0)?.Value, npc); string f = i.TargetMethod.Name; if (f == "Register") return;
			if (f is not ("Add" or "InsertAfter" or "InsertBefore" or "AddWithCustomValue")) { Report.Miss(Where(m), "of a shop: " + f); return; }
			if (f.StartsWith("Insert")) Report.Note(Where(m), "what is put between vanilla's things stands behind them");
			var a = i.Arguments.Where(x => x.Parameter.Type.Name != "NPCShop").OrderBy(x => x.Parameter.Ordinal).ToList(); var when = a.Where(x => x.Parameter.Type is IArrayTypeSymbol { ElementType.Name: "Condition" } || x.Parameter.Type.Name == "Condition").SelectMany(x => When(x.Value)).ToList(); var plain = a.Where(x => x.Parameter.Type.Name != "Condition" && x.Parameter.Type is not IArrayTypeSymbol).Select(x => x.Value).ToList();
			object item = i.TargetMethod.TypeArguments.FirstOrDefault() is { } g ? Key(g) is { } key ? new Named(key) : null : null, price = null; if (item == null && i.TargetMethod.TypeArguments.Length == 0) { int n = f.StartsWith("Insert") ? 1 : 0; if (n < plain.Count) { var e = Bare(FromLocal(plain[n])); item = Told(e); if (e is IObjectCreationOperation { Type.Name: "Item" } made1) { item = Told(made1.Arguments[0].Value); price = made1.Initializer?.Initializers.OfType<ISimpleAssignmentOperation>().FirstOrDefault(s => s.Target is IMemberReferenceOperation { Member.Name: "shopCustomPrice" })?.Value is { } own ? Told(own) : null; } plain.RemoveRange(0, n + 1); } }
			if (f == "AddWithCustomValue") price = plain.Count > 0 ? Told(plain[0]) : null; Row(o, npc, item, price, when);
		}
		void Do(IOperation s, string npc)
		{
			switch (s)
			{
				case null or IEmptyOperation or IReturnOperation: return; case IBlockOperation b: foreach (var x in b.Operations) Do(x, npc); return; case IExpressionStatementOperation e: Chain(e.Operation, npc); return;
				case IVariableDeclarationGroupOperation d: foreach (var x in d.Declarations.SelectMany(y => y.Declarators)) if (x.Symbol.Type.Name == "NPCShop") Chain(x.GetVariableInitializer()?.Value, npc); return;
				case IConditionalOperation c when Bare(c.Condition) is IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals } q && Bare(FromLocal(q.LeftOperand)) is IPropertyReferenceOperation { Property.Name: "NpcType" } && Told(q.RightOperand) is { } n: Do(c.WhenTrue, Vanilla("NPCID", n)); Do(c.WhenFalse, npc); return;
				default: Report.Miss(Where(m), "of a shop: " + Short(s.Syntax)); return;
			}
		}
		Do(Body(m), whose);
	}

	static string Won(string mark) => $"(of_world(world::DOWNED_{mark}) != 0.0)"; static string Is(string mark) => $"(of_world(world::{mark}) != 0.0)"; static string Here(string mark) => $"Player(tmod_rt::me()).is(player::{mark})"; static string Moon(string how) => $"{{ let m_ = of_world(world::MOON_PHASE) as i32; {how} }}";
	/// The conditions tModLoader has ready.
	static readonly Dictionary<string, string> Ready1 = new()
	{
		["Hardmode"] = Is("HARD_MODE"), ["PreHardmode"] = "!" + Is("HARD_MODE"), ["RemixWorld"] = Is("REMIX_WORLD"), ["NotRemixWorld"] = "!" + Is("REMIX_WORLD"), ["ZenithWorld"] = Is("ZENITH_WORLD"), ["NotZenithWorld"] = "!" + Is("ZENITH_WORLD"), ["ForTheWorthyWorld"] = Is("GET_GOOD_WORLD"), ["CrimsonWorld"] = Is("CRIMSON"), ["CorruptWorld"] = "!" + Is("CRIMSON"), ["BloodMoon"] = Is("BLOOD_MOON"), ["NotBloodMoon"] = "!" + Is("BLOOD_MOON"), ["Eclipse"] = Is("ECLIPSE"), ["TimeDay"] = Is("DAY"), ["TimeNight"] = "!" + Is("DAY"), ["InExpertMode"] = Is("EXPERT"), ["InMasterMode"] = Is("MASTER"), ["BirthdayParty"] = Is("PARTY"),
		["DownedKingSlime"] = Won("SLIME_KING"), ["DownedEyeOfCthulhu"] = Won("BOSS1"), ["DownedEowOrBoc"] = Won("BOSS2"), ["DownedSkeletron"] = Won("BOSS3"), ["DownedQueenBee"] = Won("QUEEN_BEE"), ["DownedDeerclops"] = Won("DEERCLOPS"), ["DownedQueenSlime"] = Won("QUEEN_SLIME"), ["DownedDestroyer"] = Won("MECH_BOSS1"), ["DownedTwins"] = Won("MECH_BOSS2"), ["DownedSkeletronPrime"] = Won("MECH_BOSS3"), ["DownedMechBossAny"] = Won("MECH_BOSS_ANY"), ["DownedMechBossAll"] = $"({Won("MECH_BOSS1")} && {Won("MECH_BOSS2")} && {Won("MECH_BOSS3")})",
		["DownedPlantera"] = Won("PLANT_BOSS"), ["DownedGolem"] = Won("GOLEM_BOSS"), ["DownedEmpressOfLight"] = Won("EMPRESS_OF_LIGHT"), ["DownedDukeFishron"] = Won("FISHRON"), ["DownedCultist"] = Won("ANCIENT_CULTIST"), ["DownedMoonLord"] = Won("MOONLORD"), ["DownedGoblinArmy"] = Won("GOBLINS"), ["DownedPirates"] = Won("PIRATES"), ["DownedMartians"] = Won("MARTIANS"), ["DownedFrostLegion"] = Won("FROST"), ["DownedEverscream"] = Won("CHRISTMAS_TREE"), ["DownedSantaNK1"] = Won("CHRISTMAS_SANTANK"), ["DownedIceQueen"] = Won("CHRISTMAS_ICE_QUEEN"), ["DownedMourningWood"] = Won("HALLOWEEN_TREE"), ["DownedPumpking"] = Won("HALLOWEEN_KING"), ["DownedClown"] = Won("CLOWN"),
		["InGraveyard"] = Here("ZONE_GRAVEYARD"), ["InSnow"] = Here("ZONE_SNOW"), ["InJungle"] = Here("ZONE_JUNGLE"), ["InBeach"] = Here("ZONE_BEACH"), ["InDesert"] = Here("ZONE_DESERT"), ["InHallow"] = Here("ZONE_HALLOW"), ["InCorrupt"] = Here("ZONE_CORRUPT"), ["InCrimson"] = Here("ZONE_CRIMSON"), ["InDungeon"] = Here("ZONE_DUNGEON"), ["InSpace"] = Here("ZONE_SKY_HEIGHT"), ["InUnderworldHeight"] = Here("ZONE_UNDERWORLD_HEIGHT"), ["InGlowshroom"] = Here("ZONE_GLOWSHROOM"),
		["HappyEnoughToSellPylons"] = $"({Is("REMIX_WORLD")} || Player(tmod_rt::me()).get(player::PRICES) < 0.9)", ["HappyEnough"] = "(Player(tmod_rt::me()).get(player::PRICES) < 0.9)", ["AnotherTownNPCNearby"] = "(act(act::NEIGHBOURS, tmod_rt::me(), [2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]) != 0)",
		["MoonPhasesEven"] = Moon("m_ % 2 == 0"), ["MoonPhasesOdd"] = Moon("m_ % 2 == 1"), ["MoonPhasesHalf0"] = Moon("m_ / 4 == 0"), ["MoonPhasesHalf1"] = Moon("m_ / 4 == 1"), ["MoonPhases26"] = Moon("m_ == 2 || m_ == 6"), ["MoonPhases04"] = Moon("m_ == 0 || m_ == 4"), ["MoonPhases15"] = Moon("m_ == 1 || m_ == 5"), ["MoonPhases37"] = Moon("m_ == 3 || m_ == 7"), ["MoonPhaseFull"] = Moon("m_ == 0"), ["MoonPhaseNew"] = Moon("m_ == 4"),
	};
	/// Whether a condition holds, as Rust.
	string Holds(IOperation o, int depth = 0)
	{
		o = Bare(FromLocal(o)); if (depth > 6) throw new Unknown(o, "this condition");
		if (o.DescendantsAndSelf().OfType<IAnonymousFunctionOperation>().FirstOrDefault() is { } f) return f.Body.Operations.Length == 1 && f.Body.Operations[0] is IReturnOperation { ReturnedValue: { } r } ? E(r) : throw new Unknown(o, "a condition of several steps");
		if (o.DescendantsAndSelf().OfType<IMethodReferenceOperation>().FirstOrDefault() is { Method: { IsStatic: true } named } && Only(named) is { } answer) return E(answer);
		if (o is IMemberReferenceOperation { Member: var m }) { if (m.DeclaringSyntaxReferences.Length == 0) return m.ContainingType.Name == "Condition" && Ready1.TryGetValue(m.Name, out string known) ? known : throw new Unknown(o, "the condition " + m.Name); if (First(m) is { } first) return Holds(first, depth + 1); if (m is IPropertySymbol p && Only(p.GetMethod) is { } got) return Holds(got, depth + 1); }
		if (o is IInvocationOperation { TargetMethod.ContainingType.Name: "Condition" } i)
			switch (i.TargetMethod.Name) { case "NpcIsPresent": return $"{{ let k_ = {E(i.Arguments[0].Value)}; npcs().any(|n| n.active() && n.kind() == k_) }}"; case "PlayerCarriesItem": return $"{{ let k_ = {E(i.Arguments[0].Value)}; carried(Player(tmod_rt::me())).any(|i| i.kind() == k_ && !is_air(i)) }}"; }
		throw new Unknown(o, "this condition");
	}
	void Sold(Action<string, string> put)
	{
		foreach (var (npc, all) in unsure)
		{
			var arms = new StringBuilder(); string of = npc.StartsWith(Name + ":") ? npc[(Name.Length + 1)..] : npc;
			for (int n = 0; n < all.Count; n++)
			{
				var (was, at, self0) = (now, inside, self); var needs = now = new Made(); inside = all[n].In; self = null; string line = "false";
				try { string text = string.Join(" && ", all[n].When.Select(w => "(" + Holds(w) + ")")); if (!needs.Needs.All(Good)) throw new Unknown(all[n].When[0], "it needs something that could not be translated"); line = text; }
				catch (Unknown e) { Report.Miss(Where(all[n].In), "something is not sold: " + e.Message); } finally { (now, inside, self) = (was, at, self0); }
				arms.Append($"{n} => {line},\n");
			}
			put($"npc_{of}_sells(_npc: i32, n: i32) -> i32", $"#[allow(unused_parens)]\nlet sold: bool = match n {{\n{arms}_ => false,\n}};\nsold as i32");
		}
	}

	// ---- What rides

	static readonly Dictionary<string, (string Field, char Kind)> OfMount = new() { ["_frame"] = ("MOUNT_FRAME", 'i'), ["_frameCounter"] = ("MOUNT_FRAME_TIME", 'f'), ["_frameExtra"] = ("MOUNT_MORE_FRAME", 'i'), ["_frameExtraCounter"] = ("MOUNT_MORE_TIME", 'f'), ["_abilityCooldown"] = ("MOUNT_COOLDOWN", 'i'), ["_abilityCharge"] = ("MOUNT_CHARGE", 'i'), ["_flyTime"] = ("MOUNT_FLY_TIME", 'i'), ["_fatigue"] = ("MOUNT_FATIGUE", 'f'), ["_aiming"] = ("MOUNT_AIMS", 'b') };
	/// A mount is known by who rides it.
	Place LandPlace(IOperation o)
	{
		if (o is IMemberReferenceOperation { Member: { ContainingType: { Name: "Mount" } of, Name: var n, DeclaringSyntaxReferences.Length: 0 }, Instance: { } on } && of.ContainingNamespace.ToDisplayString() == "Terraria")
		{
			string pre = $"let e_ = {E(on)};"; if (OfMount.TryGetValue(n, out var f)) return new(pre, f.Kind == 'b' ? $"e_.is(player::{f.Field})" : f.Kind == 'f' ? $"e_.get(player::{f.Field})" : $"e_.whole(player::{f.Field})", v => f.Kind == 'f' ? $"e_.set(player::{f.Field}, {v});" : $"e_.put(player::{f.Field}, {v});");
			string read = n switch { "Active" => "e_.is(player::MOUNTED)", "Type" or "_type" => "e_.whole(player::MOUNT)", "RunSpeed" => "e_.get(player::MOUNT_SPEED)", _ => null }; if (read != null) return new(pre, read, v => throw new Unknown(o, "a change of its mount"));
		}
		// Numbers a kind has in vanilla's lists, which its own SetStaticDefaults put there.
		if (o is IArrayElementReferenceOperation { Indices.Length: 1, ArrayReference: IFieldReferenceOperation { Field: { ContainingType: { Name: "Sets", ContainingType.Name: "NPCID" }, Name: "AttackFrameCount" or "ExtraFramesCount" or "AttackTime" or "AttackType" or "DangerDetectRange" or "AttackAverageChance" } list } } of1 && concrete != null && Kind(concrete) == "ModNPC" && Bare(of1.Indices[0]) is IPropertyReferenceOperation { Property.Name: "Type", Instance: IInstanceReferenceOperation })
			return new("", Literal((townSets.TryGetValue(concrete, out var own) ? own : townSets[concrete] = Values(Own(concrete, "SetStaticDefaults"), "NPC", out _)).GetValueOrDefault("[" + list.Name + "]") is { } v1 and not (string or bool or Named) ? v1 : throw new Unknown(o, "what it says of itself there"), of1.Type, o), v => throw new Unknown(o, "a change of vanilla's lists"));
		if (o is IFieldReferenceOperation { Field: { IsStatic: true, Name: "npcChatText", ContainingType.Name: "Main" } }) return new("", "Str::of(\"\")", v => $"talks(({v}).or_empty());");
		return null;
	}
	readonly Dictionary<INamedTypeSymbol, Dictionary<string, object>> townSets = new(SymbolEqualityComparer.Default);
	string LandValue(IOperation o)
	{
		switch (o)
		{
			case IFieldReferenceOperation { Field: { Name: "mount", ContainingType.Name: "Player" }, Instance: { } on }: return E(on);
			case IMemberReferenceOperation { Instance: IPropertyReferenceOperation { Property.Name: "MountData" }, Member: var m } when concrete != null && mountsSay.TryGetValue(concrete, out var say): return say.GetValueOrDefault(m.Name) is { } v && v is not (object[] or Named or string) ? Literal(v, TypeOf(m), o) : !say.ContainsKey(m.Name) && TypeOf(m).SpecialType is SpecialType.System_Int32 or SpecialType.System_Single ? Literal(0, TypeOf(m), o) : throw new Unknown(o, "this of a mount");
			case IPropertyReferenceOperation { Property: { Name: "GivenName", ContainingType.Name: "NPC" }, Instance: { } who }: return $"Str::of(&name_of(names::TOWNSPERSON, {E(who)}.0, false))";
			case IPropertyReferenceOperation { Property: { Name: "PartyIsUp", ContainingType.Name: "BirthdayParty" } }: return "(of_world(world::PARTY) != 0.0)";
			case IConversionOperation { OperatorMethod: { }, Operand: { Type.Name: "WeightedRandom" } drawn }: return $"({E(drawn)}).one()";
			case IObjectCreationOperation { Type: INamedTypeSymbol { Name: "WeightedRandom" } w }: return $"Weighted::<{Type(w.TypeArguments[0], o)}>::new()";
		}
		return null;
	}
	string LandCall(IInvocationOperation i)
	{
		var m = i.TargetMethod.ReducedFrom ?? i.TargetMethod; var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToArray(); string A(int n) => E(a[n]);
		// Another mod that is not there: a method that asks for it first ends there.
		if (m.IsStatic && IsOwn(m.ContainingType) && Body(m) is { } b && Statements(b).FirstOrDefault() is IConditionalOperation { Condition: IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals, LeftOperand: var other, RightOperand.ConstantValue: { HasValue: true, Value: null } }, WhenTrue: { } then } && Bare(other) is IMemberReferenceOperation { Member: { IsStatic: true } foreign } && TypeOf(foreign).ToDisplayString() == "Terraria.ModLoader.Mod" && then.DescendantsAndSelf().OfType<IReturnOperation>().FirstOrDefault() is { ReturnedValue: { ConstantValue.HasValue: true } none }) return E(none);
		switch (m.ContainingType.Name + "." + m.Name)
		{
			case "ILocalizedModTypeExtensions.GetLocalizedValue" or "ILocalizedModTypeExtensions.GetLocalization":
			{
				var of = Bare(a[0]) is IInstanceReferenceOperation ? concrete ?? inside.ContainingType : Bare(a[0]).Type as INamedTypeSymbol; if (of == null || !Names.ContainsKey(of)) throw new Unknown(i, "whose text this is");
				Texts(); return $"told(TEXTS, &cat(&[&Str::of({Table.Text(TextsOf(of))}), &({A(1)})]), &[])";
			}
			case "Main.GetMoonPhase": return "(of_world(world::MOON_PHASE) as i32)"; case "Rectangle.Inflate" when a.Length == 2: return $"{E(i.Instance)}.inflate({A(0)}, {A(1)})"; case "Player.FloorVisuals": Report.Note(Where(inside), "what the ground does to who walks on it is as always"); return "()";
			case "WeightedRandom.Add": return $"{E(i.Instance)}.add({A(0)}, {A(1)})"; case "WeightedRandom.Get": return $"({E(i.Instance)}).one()";
			case "Mount.SetMount" when a.Length >= 2: return $"{{ act(act::RIDE, {A(1)}.0, [({A(0)}) as f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]); }}"; case "Mount.Dismount": return $"{{ act(act::STAND_ALONE, {A(0)}.0, [0.0; 7]); }}";
			case "ModContent.MountType" or "ModContent.PrefixType" when Value(i) is Named n: return Number(m.Name[..^4].ToUpperInvariant(), n.Key);
		}
		return null;
	}

	/// What the port calls for them.
	void LandCode(INamedTypeSymbol t, Func<string, string> hook, Action<string, string> put, string start)
	{
		string n = Names[t], one = "let mut skip = false; ";
		switch (Kind(t))
		{
			case "ModBiome": if (hook("IsBiomeActive") is { } here) around[2].Add($"set_biome(Player(p), \"{n}\", {here}(Player(p)));"); break;
			case "ModPrefix": if (hook("ApplyAccessoryEffects") is { } gives) put($"prefix_{n}_equip(p: i32)", start + $"{gives}(Player(p));"); break;
			case "ModMount":
				if (hook("UpdateEffects") is { } tick) put($"mount_{n}_tick(p: i32)", start + $"{tick}(Player(p));"); if (hook("UpdateFrame") is { } frame) put($"mount_{n}_frame(p: i32, state: i32, x: f32, y: f32) -> i32", $"{frame}(Player(p), state, V2(x, y)) as i32"); if (hook("UseAbility") is { } able) put($"mount_{n}_ability(p: i32, x: f32, y: f32, on: i32)", $"{able}(Player(p), V2(x, y), on != 0);");
				if (hook("SetMount") is { } up) put($"mount_{n}_on(p: i32) -> i32", one + $"{up}(Player(p), &mut skip); !skip as i32"); if (hook("Dismount") is { } down) put($"mount_{n}_off(p: i32) -> i32", one + $"{down}(Player(p), &mut skip); !skip as i32"); break;
			case "ModNPC":
				if (hook("GetChat") is { } chat) put($"npc_{n}_chat(p: i32)", $"let said = {chat}(Npc(p));\nif !said.is_empty() {{ talks(said.or_empty()); }}"); if (hook("CanTownNPCSpawn") is { } may) put($"npc_{n}_can_arrive() -> i32", $"{may}({(Me(Own(t, "CanTownNPCSpawn")) == null ? "" : "Npc(200), ")}npcs().filter(|n| n.active() && n.is(npc::TOWN)).count() as i32) as i32");
				if (files.TryGetValue("talks.toml", out var all) && hook("OnChatButtonClicked") is { } click) for (int b = 1; b <= 2; b++) if (all.ToString().Contains($"name = \"{n}_{b}\"")) put($"talk_{n}_{b}(_p: i32, who: i32)", $"let mut shop = Str::of(\"\");\n{click}(Npc(who), {(b == 1 ? "true" : "false")}, &mut shop);"); break;
		}
	}
	/// A button that nothing answers is none.
	void OnlyAnswered(string code) { if (!files.TryGetValue("talks.toml", out var all)) return; var kept = System.Text.RegularExpressions.Regex.Split(all.ToString(), @"(?=^\[\[)", System.Text.RegularExpressions.RegexOptions.Multiline).Where(p => System.Text.RegularExpressions.Regex.Match(p, "^name = \"(.*)\"", System.Text.RegularExpressions.RegexOptions.Multiline) is { Success: true } m && (code ?? "").Contains($"fn talk_{m.Groups[1].Value}(")).ToList(); if (kept.Count == 0) files.Remove("talks.toml"); else files["talks.toml"] = new StringBuilder(string.Concat(kept)); }
}
