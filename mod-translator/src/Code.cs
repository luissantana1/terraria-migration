// A mod's methods as Rust, from Roslyn's operation tree (as tools/worldgen-translate of the port does it). A method is translated whole or not at all: what is not
// known ends in the report with its place, and what needs such a method is left out with it.
using System.Text.RegularExpressions; using System; using System.Collections.Generic; using System.Globalization; using System.Linq; using System.Text;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

class Unknown : Exception { public Unknown(IOperation at, string what) : base(what + (at == null ? "" : " in " + Line(at.Syntax))) { } static string Line(SyntaxNode n) { string t = System.Text.RegularExpressions.Regex.Replace(n.ToString(), @"\s+", " "); return "`" + (t.Length > 110 ? t[..110] + "..." : t) + "`"; } }

partial class Translation
{
	class Made { public string Name, Text, Error; public bool Cut; public HashSet<Made> Needs = new(); }
	class ByBoth : IEqualityComparer<(IMethodSymbol M, INamedTypeSymbol As)> { static readonly SymbolEqualityComparer E = SymbolEqualityComparer.Default; public bool Equals((IMethodSymbol M, INamedTypeSymbol As) a, (IMethodSymbol M, INamedTypeSymbol As) b) => E.Equals(a.M, b.M) && E.Equals(a.As, b.As); public int GetHashCode((IMethodSymbol M, INamedTypeSymbol As) a) => E.GetHashCode(a.M) * 31 + E.GetHashCode(a.As); }
	readonly Dictionary<(IMethodSymbol M, INamedTypeSymbol As), Made> made = new(new ByBoth()); readonly SortedDictionary<string, string> statics = new(StringComparer.Ordinal);
	readonly Dictionary<ISymbol, string> fields = new(SymbolEqualityComparer.Default); Made now; IMethodSymbol inside; int labels; readonly Dictionary<ILabelSymbol, string> jumps = new(SymbolEqualityComparer.Default);
	readonly HashSet<ILocalSymbol> dusts = new(SymbolEqualityComparer.Default);

	static string Full(ISymbol s) => s.ContainingType?.ToDisplayString() + "." + s.Name;
	static readonly HashSet<string> Words = new("as break const continue crate else enum extern false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type unsafe use where while async await dyn abstract become box do final macro override priv typeof unsized virtual yield try me gen".Split(' '));
	static string Id(string n) { n = new string(n.Select(c => char.IsAsciiLetterOrDigit(c) || c == '_' ? c : '_').ToArray()); return Words.Contains(n) || char.IsUpper(n[0]) ? n + "_" : n; }

	/// What the types a method is asked with stand for, while it is written.
	static Dictionary<ITypeSymbol, ITypeSymbol> meant = new(SymbolEqualityComparer.Default);
	ITypeSymbol Meant(ITypeSymbol t) => t is ITypeParameterSymbol && meant.TryGetValue(t, out var real) ? real : t is IArrayTypeSymbol { Rank: 1 } a && !SymbolEqualityComparer.Default.Equals(Meant(a.ElementType), a.ElementType) ? C.CreateArrayTypeSymbol(Meant(a.ElementType)) : t is INamedTypeSymbol { IsGenericType: true } g && g.TypeArguments.Any(x => !SymbolEqualityComparer.Default.Equals(Meant(x), x)) ? g.OriginalDefinition.Construct(g.TypeArguments.Select(Meant).ToArray()) : t;
	string Type(ITypeSymbol t, IOperation at)
	{
		t = Meant(t); if (t.IsReferenceType && t.NullableAnnotation == NullableAnnotation.Annotated) t = t.WithNullableAnnotation(NullableAnnotation.None);
		if (t is INamedTypeSymbol { EnumUnderlyingType: { } e }) t = e;
		switch (t.SpecialType)
		{
			case SpecialType.System_Boolean: return "bool"; case SpecialType.System_SByte: return "i8"; case SpecialType.System_Byte: return "u8"; case SpecialType.System_Int16: return "i16"; case SpecialType.System_UInt16: return "u16"; case SpecialType.System_Int32: return "i32";
			case SpecialType.System_UInt32: return "u32"; case SpecialType.System_Int64: return "i64"; case SpecialType.System_UInt64: return "u64"; case SpecialType.System_Single: return "f32"; case SpecialType.System_Double: return "f64"; case SpecialType.System_Void: return "()";
		}
		if (t is INamedTypeSymbol { OriginalDefinition.SpecialType: SpecialType.System_Nullable_T } n) return "Option<" + Type(n.TypeArguments[0], at) + ">";
		return t.ToDisplayString() switch { "Microsoft.Xna.Framework.Vector2" => "V2", "Terraria.Player" => "Player", "Terraria.NPC" => "Npc", "Terraria.Projectile" => "Projectile", "Terraria.Dust" => "Dust", "Terraria.NPC.HitInfo" or "Terraria.Player.HurtInfo" => "Hit", "Terraria.GameContent.ItemDropRules.DropAttemptInfo" => "Falls", var s => MoreType(t, at) ?? throw new Unknown(at, "the type " + s) };
	}
	static bool Nothing(ITypeSymbol t) => t.Name is "IEntitySource" or "PlayerDeathReason" || t.Name == "DamageClass" || t.AllInterfaces.Any(i => i.Name == "IEntitySource");
	static bool Float(ITypeSymbol t) => t?.SpecialType is SpecialType.System_Single or SpecialType.System_Double;

	string Literal(object v, ITypeSymbol t, IOperation at)
	{
		string r = t.TypeKind == TypeKind.Enum || t.SpecialType != SpecialType.None ? null : "";
		switch (v)
		{
			case bool b: return b ? "true" : "false"; case string s: return "Str::of(" + Table.Text(s) + ")"; case char c: return c is >= ' ' and <= '~' and not ('\'' or '\\') ? "'" + c + "'" : "'\\u{" + ((int)c).ToString("x") + "}'";
			case float f: r = float.IsNaN(f) ? "f32::NAN" : float.IsInfinity(f) ? (f > 0 ? "f32::INFINITY" : "f32::NEG_INFINITY") : f.ToString("R", CultureInfo.InvariantCulture) + "f32"; break;
			case double d: r = double.IsNaN(d) ? "f64::NAN" : double.IsInfinity(d) ? (d > 0 ? "f64::INFINITY" : "f64::NEG_INFINITY") : d.ToString("R", CultureInfo.InvariantCulture) + "f64"; break;
			case null: throw new Unknown(at, "null"); default: r = Convert.ToString(v, CultureInfo.InvariantCulture) + Type(t, at); break;
		}
		return r.StartsWith("-") ? "(" + r + ")" : r;
	}

	// ---- What can be read and written

	/// `Pre` names what must be looked up only once.
	record Place(string Pre, string Get, Func<string, string> Set);
	static readonly Dictionary<string, (string Field, char Kind)> Common = new() { ["width"] = ("WIDTH", 'i'), ["height"] = ("HEIGHT", 'i'), ["active"] = ("ACTIVE", 'b'), ["direction"] = ("DIRECTION", 'i') };
	static readonly Dictionary<string, Dictionary<string, (string, char)>> Things = new()
	{
		["Projectile"] = new() { ["type"] = ("KIND", 'i'), ["owner"] = ("OWNER", 'i'), ["damage"] = ("DAMAGE", 'i'), ["knockBack"] = ("KNOCK_BACK", 'f'), ["rotation"] = ("ROTATION", 'f'), ["scale"] = ("SCALE", 'f'), ["alpha"] = ("ALPHA", 'i'), ["timeLeft"] = ("TIME_LEFT", 'i'), ["penetrate"] = ("PENETRATE", 'i'), ["light"] = ("LIGHT", 'f'), ["tileCollide"] = ("TILE_COLLIDE", 'b'), ["frame"] = ("FRAME", 'i'), ["frameCounter"] = ("FRAME_COUNTER", 'i'), ["spriteDirection"] = ("SPRITE_DIRECTION", 'i'), ["extraUpdates"] = ("EXTRA_UPDATES", 'i'), ["netUpdate"] = ("NET_UPDATE", 'b'), ["friendly"] = ("FRIENDLY", 'b'), ["hostile"] = ("HOSTILE", 'b'), ["hide"] = ("HIDE", 'b') },
		["NPC"] = new() { ["type"] = ("KIND", 'i'), ["target"] = ("TARGET", 'i'), ["life"] = ("LIFE", 'i'), ["lifeMax"] = ("LIFE_MAX", 'i'), ["damage"] = ("DAMAGE", 'i'), ["defense"] = ("DEFENSE", 'i'), ["rotation"] = ("ROTATION", 'f'), ["scale"] = ("SCALE", 'f'), ["alpha"] = ("ALPHA", 'i'), ["knockBackResist"] = ("KNOCK_BACK_RESIST", 'f'), ["lifeRegen"] = ("LIFE_REGEN", 'i'), ["spriteDirection"] = ("SPRITE_DIRECTION", 'i'), ["friendly"] = ("FRIENDLY", 'b'), ["townNPC"] = ("TOWN", 'b'), ["boss"] = ("BOSS", 'b'), ["noGravity"] = ("NO_GRAVITY", 'b'), ["noTileCollide"] = ("NO_TILE_COLLIDE", 'b'), ["netUpdate"] = ("NET_UPDATE", 'b') },
		["Player"] = new() { ["lifeRegenTime"] = ("LIFE_REGEN_TIME", 'f'), ["statLife"] = ("LIFE", 'i'), ["statLifeMax2"] = ("LIFE_MAX", 'i'), ["statMana"] = ("MANA", 'i'), ["statManaMax2"] = ("MANA_MAX", 'i'), ["dead"] = ("DEAD", 'b'), ["statDefense"] = ("DEFENSE", 'i'), ["lifeRegen"] = ("LIFE_REGEN", 'i'), ["moveSpeed"] = ("MOVE_SPEED", 'f'), ["itemTime"] = ("ITEM_TIME", 'i'), ["itemAnimation"] = ("ITEM_ANIMATION", 'i'), ["itemRotation"] = ("ITEM_ROTATION", 'f'), ["gravDir"] = ("GRAVITY", 'f'), ["controlUseItem"] = ("USING", 'b'), ["channel"] = ("CHANNEL", 'b'), ["altFunctionUse"] = ("ALT_USE", 'i'), ["jumpSpeedBoost"] = ("JUMP_SPEED", 'f'), ["maxRunSpeed"] = ("RUN_SPEED", 'f'), ["noFallDmg"] = ("NO_FALL_DAMAGE", 'b'), ["wingTime"] = ("WING_TIME", 'f'), ["manaCost"] = ("MANA_COST", 'f'), ["numMinions"] = ("MINIONS", 'i'), ["maxMinions"] = ("MINIONS_MAX", 'i'), ["endurance"] = ("ENDURANCE", 'f'), ["thorns"] = ("THORNS", 'f'), ["controlUseTile"] = ("USING_TILE", 'b'), ["respawnTimer"] = ("RESPAWN", 'i'), ["pickSpeed"] = ("PICK_SPEED", 'f') },
		["Item"] = new() { ["type"] = ("KIND", 'i'), ["stack"] = ("STACK", 'i'), ["maxStack"] = ("STACK_MOST", 'i'), ["pick"] = ("PICK", 'i'), ["axe"] = ("AXE", 'i'), ["hammer"] = ("HAMMER", 'i'), ["damage"] = ("DAMAGE", 'i'), ["defense"] = ("DEFENSE", 'i'), ["crit"] = ("CRIT", 'i'), ["knockBack"] = ("KNOCK_BACK", 'f'), ["useTime"] = ("USE_TIME", 'i'), ["useAnimation"] = ("USE_ANIMATION", 'i'), ["useStyle"] = ("USE_STYLE", 'i'), ["shoot"] = ("SHOOT", 'i'), ["shootSpeed"] = ("SHOOT_SPEED", 'f'), ["rare"] = ("RARE", 'i'), ["value"] = ("VALUE", 'i'), ["buffType"] = ("BUFF", 'i'), ["buffTime"] = ("BUFF_TIME", 'i'), ["fishingPole"] = ("FISHING", 'i'), ["createTile"] = ("TILE", 'i'), ["createWall"] = ("WALL", 'i'), ["accessory"] = ("ACCESSORY", 'b'), ["consumable"] = ("CONSUMABLE", 'b'), ["healLife"] = ("HEAL_LIFE", 'i'), ["healMana"] = ("HEAL_MANA", 'i'), ["mana"] = ("MANA", 'i'), ["prefix"] = ("PREFIX", 'i'), ["favorited"] = ("FAVORITE", 'b'), ["ammo"] = ("AMMO", 'i'), ["useAmmo"] = ("USE_AMMO", 'i'), ["autoReuse"] = ("AUTO_USE", 'b'), ["headSlot"] = ("HEAD", 'i'), ["bodySlot"] = ("BODY", 'i'), ["legSlot"] = ("LEGS", 'i'), ["scale"] = ("SCALE", 'f'), ["shoeSlot"] = ("SHOE", 'i'), ["wingSlot"] = ("WING", 'i') },
		["Entity"] = new(), ["Dust"] = new() { ["type"] = ("KIND", 'i'), ["active"] = ("ACTIVE", 'b'), ["rotation"] = ("ROTATION", 'f'), ["scale"] = ("SCALE", 'f'), ["alpha"] = ("ALPHA", 'i'), ["noGravity"] = ("NO_GRAVITY", 'b'), ["noLight"] = ("NO_LIGHT", 'b'), ["fadeIn"] = ("FADE_IN", 'f') },
	};
	static readonly Dictionary<string, string> Most = new() { ["maxProjectiles"] = "1000", ["maxNPCs"] = "200", ["maxBuffs"] = "44", ["MaxBuffs"] = "44", ["maxPlayers"] = "255", ["maxDust"] = "6000", ["maxItems"] = "400", ["maxGore"] = "600", ["maxBuffTypes"] = "", ["maxChests"] = "8000" };
	static readonly Dictionary<string, string> World = new() { ["dayTime"] = "DAY", ["_shouldUseWindyDayMusic"] = "WINDY", ["IsItAHappyWindyDay"] = "WINDY", ["hardMode"] = "HARD_MODE", ["bloodMoon"] = "BLOOD_MOON", ["eclipse"] = "ECLIPSE", ["raining"] = "RAIN", ["expertMode"] = "EXPERT", ["masterMode"] = "MASTER", ["time"] = "TIME", ["moonPhase"] = "MOON_PHASE", ["maxTilesX"] = "WIDTH", ["maxTilesY"] = "HEIGHT", ["worldSurface"] = "SURFACE", ["rockLayer"] = "ROCK", ["netMode"] = "SIDE", ["myPlayer"] = "ME" };
	static readonly Dictionary<string, (string X, string Y)> Parts = new() { ["Center"] = ("0.5", "0.5"), ["Top"] = ("0.5", "0.0"), ["Bottom"] = ("0.5", "1.0"), ["Left"] = ("0.0", "0.5"), ["Right"] = ("1.0", "0.5"), ["TopLeft"] = ("0.0", "0.0"), ["TopRight"] = ("1.0", "0.0"), ["BottomLeft"] = ("0.0", "1.0"), ["BottomRight"] = ("1.0", "1.0") };

	static string Bits(Optional<object> v, ITypeSymbol t) => !v.HasValue ? null : v.Value switch
	{
		null => null, bool b => b ? "1" : "0", string or char => null,
		_ when t.SpecialType == SpecialType.System_Single => BitConverter.SingleToUInt32Bits(Convert.ToSingle(v.Value)).ToString(), _ when t.SpecialType == SpecialType.System_Double => BitConverter.DoubleToUInt64Bits(Convert.ToDouble(v.Value)).ToString(),
		_ when t.SpecialType == SpecialType.System_Int64 => ((ulong)Convert.ToInt64(v.Value)).ToString(), _ when t.SpecialType is SpecialType.System_Int32 or SpecialType.System_Byte or SpecialType.System_UInt32 => ((uint)Convert.ToInt64(v.Value)).ToString(), _ => Convert.ToInt64(v.Value) == 0 ? "0" : null,
	};
	/// A function inside a function sees and changes what stands around it: it is written out where it is called. `leave`: where its `return` goes.
	string leave; int within; readonly List<IMethodSymbol> open = new();
	string Within(IInvocationOperation i)
	{
		var m = i.TargetMethod.OriginalDefinition; IOperation top = i; while (top.Parent != null) top = top.Parent; var f = top.Descendants().OfType<ILocalFunctionOperation>().FirstOrDefault(x => SymbolEqualityComparer.Default.Equals(x.Symbol, m));
		if (f?.Body != null && !m.IsGenericMethod && f.Body.Descendants().Any(d => d is IInvocationOperation again && SymbolEqualityComparer.Default.Equals(again.TargetMethod.OriginalDefinition, m)) && m.Parameters.All(p => p.RefKind == RefKind.None) && !f.Body.Descendants().Any(d => d is IInstanceReferenceOperation || d is IParameterReferenceOperation r && !SymbolEqualityComparer.Default.Equals(r.Parameter.ContainingSymbol, m)))
		{
			// What stands around it goes with it, as long as it only reads that.
			var around = f.Body.Descendants().OfType<ILocalReferenceOperation>().Select(l => l.Local).Where(l => !SymbolEqualityComparer.Default.Equals(l.ContainingSymbol, m)).Distinct<ILocalSymbol>(SymbolEqualityComparer.Default).ToList(); if (f.Body.Descendants().Any(d => d is IAssignmentOperation w && Bare(w.Target) is ILocalReferenceOperation l && around.Contains(l.Local, SymbolEqualityComparer.Default))) throw new Unknown(i, "this function inside a function");
			string call = $"inner_{Snake(m.Name)}({string.Join(", ", i.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => Fits(a.Value, a.Parameter.Type)).Concat(around.Select(l => Id(l.Name) + ".clone()")))})"; if (open.Contains(m, SymbolEqualityComparer.Default)) return call; string was1 = leave, ret = Type(m.ReturnType, i); leave = "'whole"; open.Add(m);
			try { string body = string.Concat(f.Body.Operations.Select(S)); return $"{{ fn inner_{Snake(m.Name)}({string.Join(", ", m.Parameters.Select(p => $"mut {Id(p.Name)}: {Type(p.Type, i)}").Concat(around.Select(l => $"{Id(l.Name)}: {Type(l.Type, i)}")))}) -> {ret} {{ 'whole: {{\n{body}{(ret == "()" ? "" : "#[allow(unreachable_code)]\n{ unreachable!() }\n")}}} }} {call} }}"; } finally { leave = was1; open.RemoveAt(open.Count - 1); }
		}
		if (f?.Body == null || m.IsGenericMethod || m.Parameters.Any(p => p.RefKind != RefKind.None && f.Body.Descendants().Any(d => d is IAssignmentOperation w && Bare(w.Target) is IParameterReferenceOperation r && SymbolEqualityComparer.Default.Equals(r.Parameter, p) || d is IArgumentOperation { Parameter.RefKind: RefKind.Ref or RefKind.Out } q && Bare(q.Value) is IParameterReferenceOperation r2 && SymbolEqualityComparer.Default.Equals(r2.Parameter, p))) || open.Contains(m, SymbolEqualityComparer.Default)) throw new Unknown(i, "this function inside a function");
		string back = Type(m.ReturnType, i), name = "'w" + within++, was = leave, let = string.Concat(i.Arguments.OrderBy(a => a.Parameter.Ordinal).Select((a, n) => $"let w{n}_: {Type(a.Parameter.Type, i)} = {Fits(a.Value, a.Parameter.Type)}; ")) + string.Concat(m.Parameters.Select((p, n) => p.RefKind == RefKind.None ? $"let mut {Id(p.Name)} = w{n}_; " : $"let mut r{n}_ = w{n}_; let {Id(p.Name)} = &mut r{n}_; "));
		leave = name; open.Add(m); try { string body = string.Concat(f.Body.Operations.Select(S)); return $"{{ {let}{name}: {{\n{body}{(back == "()" ? "" : "#[allow(unreachable_code)]\n{ unreachable!() }\n")}}} }}"; } finally { leave = was; open.RemoveAt(open.Count - 1); }
	}
	/// The variables of a class: their number of slots, and the slot.
	(string Static, string Slot)? Variable(IOperation o)
	{
		if (o is not IMemberReferenceOperation f || Real(f) is not { } member || member is not IFieldSymbol { IsConst: false } && !(member is IPropertySymbol ap && Auto(ap)) || member.DeclaringSyntaxReferences.Length == 0 || !member.IsStatic && IsOwn(member.ContainingType)) return null;
		var c = member.ContainingType; string k = Kind(c); bool one = member.IsStatic || k != null && Single.Contains(k) && !PerEntity(c); int n = one ? 1 : k switch { "ModProjectile" or "GlobalProjectile" => 1001, "ModNPC" or "GlobalNPC" => 201, "ModPlayer" => 256, "ModItem" => 257, "ModType" => Math.Max(1, Soles.Count), _ => throw new Unknown(o, "a variable of " + (k ?? "this class")) };
		string name = Held(member, n, o);
		string slot = one ? "0" : k == "ModItem" ? Bare(f.Instance) is IInstanceReferenceOperation ? "whose_item()" : throw new Unknown(o, "a variable of another item") : E(f.Instance) + ".0"; if (k == "ModItem" && !one) Report.Note(Where(member), "each player has it once, not each item");
		return (name, slot);
	}

	/// The names of the variables whose beginning is being worked out.
	readonly Dictionary<ISymbol, string> forming = new(SymbolEqualityComparer.Default);
	/// What holds a variable of a class, `n` of them.
	string Held(ISymbol member, int n, IOperation o)
	{
		var c = member.ContainingType;
		if (settings.ContainsKey(member)) throw new Unknown(o, "a setting that the code changes"); if (later && forming.TryGetValue(member, out string soon)) return soon; if (begins.TryGetValue(member, out var begun)) { if (begun.Error != null) throw new Unknown(o, begun.Error); now?.Needs.UnionWith(begun.Needs); }
		if (!fields.TryGetValue(member, out string name))
		{
			string Named() { string to = (Snake(c.Name) + "_" + Snake(member.Name)).ToUpperInvariant(); while (statics.ContainsKey(to) || forming.ContainsValue(to)) to += "_"; return to; }
			string type = Type(TypeOf(member), o), first = "0"; var v = First(member); bool plain = Plainly.Contains(type) && (v == null || (first = Bits(v.ConstantValue, TypeOf(member))) != null); string begin = null;
			if (!plain)
			{
				// What it begins with is worked out when it is first asked for.
				string own = Named(); forming[member] = own; stores.Add(own); bool later0 = later; later = false;
				var (was, at, self0) = (now, inside, self); self = null; now = new Made(); inside = c.InstanceConstructors.Concat(c.StaticConstructors).FirstOrDefault() ?? at; begins[member] = (now.Needs, "it begins with itself"); string why = null;
				try { begin = (v == null || v.ConstantValue is { HasValue: true, Value: null }) && type == "Pic" && PictureAtStart(member) is { } pic ? pic : v == null ? "Default::default()" : Fits(v, TypeOf(member)); } catch (Unknown e) { why = "a variable that begins with " + e.Message; } finally { begins[member] = (now.Needs, why); (now, inside) = (was, at); self = self0; forming.Remove(member); later = later0; } if (why != null) { stores.Remove(own); throw new Unknown(o, why); } now?.Needs.UnionWith(begins[member].Needs);
			}
			name = Named(); fields[member] = name; if (!plain) stores.Add(name);
			statics[name] = plain ? $"static {name}: Kept<{n}{(first == "0" ? "" : ", " + first)}> = Kept::new();" : $"thread_local! {{ static {name}: Store<{type}> = Store::new(|| {begin}); }}";
		}
		return name;
	}

	Place P(IOperation o)
	{
		o = Bare(o); if (o is IMemberReferenceOperation { Member: var other }) Ours(other, o); if (ThingPlace(o) is { } thing) return thing; if (DrawnPlace(o) is { } drawn) return drawn;
		if (o is ILocalReferenceOperation { Local: var rl } && refs.TryGetValue(rl, out var stands)) return stands; if (o is IPropertyReferenceOperation rp && Behind(rp) is { } behind) return P(behind);
		if (o is ILocalReferenceOperation or IParameterReferenceOperation) { string g0 = E(o), n = g0.EndsWith(".clone()") ? g0[..^8] : g0; return new("", g0, v => n + " = " + v + ";"); }
		if (SavedPlace(o) is { } lasting) return lasting; if (Variable(o) is { } own && stores.Contains(own.Static)) return new($"let slot_ = {own.Slot};", $"{own.Static}.with(|s_| s_.get(slot_))", v => $"{{ let v_ = {Stays(v, o.Type)}; {own.Static}.with(|s_| s_.set(slot_, v_)); }}"); else if (Variable(o) is { } kept) { own = kept; string t = Type(o.Type, o); return new($"let slot_ = {own.Slot};", $"{own.Static}.get::<{t}>(slot_)", v => $"{own.Static}.set::<{t}>(slot_, {v});"); }
		if (o is IInvocationOperation { TargetMethod: { ContainingType.Name: "Player", Name: var get } } g && get is "GetDamage" or "GetCritChance" or "GetAttackSpeed" or "GetArmorPenetration" or "GetTotalDamage" or "GetTotalCritChance" or "GetTotalArmorPenetration" or "GetTotalAttackSpeed")
		{
			return OfClass(g);
		}
		if (o is IMemberReferenceOperation { Member.Name: "Base" or "Flat", Instance: IMemberReferenceOperation { Member: { ContainingType.Name: "HitModifiers" or "HurtModifiers", Name: var part1 }, Instance: { } blow1 } } && part1 switch { "SourceDamage" => "flat", "FinalDamage" => "last_flat", "Defense" => "defense_flat", "ArmorPenetration" => "through", "Knockback" => "knock_flat", _ => null } is { } flat1) { string h1 = E(blow1).Replace(".clone()", ""); return new("", $"{h1}.{flat1}", v => $"{h1}.{flat1} = {v};"); }
		if (o is IMemberReferenceOperation { Instance.Type.Name: "StatModifier", Member.Name: "Base" or "Flat" } fixes && Bare(fixes.Instance) is IParameterReferenceOperation { Parameter: { } stat1 } && inside?.Name is "ModifyMaxStats" or "ModifyWeaponDamage") { int n1 = (inside.Name == "ModifyMaxStats" ? 2 * stat1.Ordinal : 0) + (fixes.Member.Name == "Flat" ? 1 : 0); return new("", $"fixed({n1})", v => $"fix({n1}, {v});"); }
		if (o is IMemberReferenceOperation { Member: { ContainingType.Name: "HitInfo" or "HurtInfo", Name: "Damage" or "SourceDamage" or "Knockback" or "Crit" or "HitDirection" or "Cancelled" }, Instance: { } blow2 } info1) { string h2 = E(blow2).Replace(".clone()", ""), f2 = info1.Member.Name switch { "Damage" => "damage", "SourceDamage" => "source", "Knockback" => "knock_back", "Crit" => "crit", "Cancelled" => "cancel", _ => "direction" }; return new("", $"{h2}.{f2}", v => $"{h2}.{f2} = {v};"); }
		if (o is IMemberReferenceOperation { Instance.Type.Name: "StatModifier", Member.Name: "Base" or "Flat" }) { Report.Note(Where(inside), "a fixed addition to damage is left out"); return new("", "0.0f32", v => $"let _ = {v};"); }
		if (o is IFieldReferenceOperation { Field: { Name: "X" or "Y", ContainingType.Name: "Vector2" } } c)
		{
			var p = P(c.Instance); string i = c.Field.Name == "X" ? "0" : "1"; return new(p.Pre, "(" + p.Get + ")." + i, v => $"{{ let mut p_ = {p.Get}; p_.{i} = {v}; {p.Set("p_")} }}");
		}
		if (o is IMemberReferenceOperation { Member.ContainingType.Name: "HitModifiers" or "HurtModifiers", Instance: { } hits } hm && hm.Member.Name switch { "IncomingDamageMultiplier" => "source", "SourceDamage" => "source", "FinalDamage" => "last", "FlatBonusDamage" => "flat", "ScalingBonusDamage" => "scaling", "CritDamage" => "crit_damage", "Knockback" => "knock", "HitDirectionOverride" => "way", "ArmorPenetration" => "through", "Defense" => "defense", "DefenseEffectiveness" => "effect", "ScalingArmorPenetration" => "through_part", _ => null } is { } field0) { string h0 = E(hits).Replace(".clone()", ""); return new("", $"{h0}.{field0}", v => $"{h0}.{field0} = {v};"); }
		if (o is IArrayElementReferenceOperation { ArrayReference: IFieldReferenceOperation { Field.Name: "ai" or "localAI" } list } a)
		{
			string m = list.Field.ContainingType.Name.ToLowerInvariant(); int most = m == "npc" ? 4 : 3; object at = Value(a.Indices[0]); if (at is int n && n >= most) throw new Unknown(o, "more than " + most + " of them");
			string f = $"{m}::{(list.Field.Name == "ai" ? "AI0" : "LOCAL0")} + i_"; return new($"let e_ = {E(list.Instance)}; let i_ = {E(a.Indices[0])};", $"e_.get({f})", v => $"e_.set({f}, {v});");
		}
		if (MorePlace(o) is { } more) return more; if (o is IPropertyReferenceOperation { Property: { SetMethod: { DeclaringSyntaxReferences.Length: > 0 } put } } own2 && !Auto(own2.Property)) return new("", E(o), v => Own(put, own2.Instance, ((IPropertyReferenceOperation)o).Arguments.Select(x => E(x.Value)).Append(v).ToArray(), o) + ";");
		if (o is IMemberReferenceOperation { Instance: { Type.Name: "Entity" } body } er && er.Member.ContainingType.Name == "Entity" && Common.TryGetValue(er.Member.Name, out var shared)) return new($"let e_ = {E(body)};", shared.Kind == 'b' ? $"e_.is(projectile::{shared.Field})" : $"e_.whole(projectile::{shared.Field})", v => $"e_.put(projectile::{shared.Field}, {v});");
		if (o is IMemberReferenceOperation { Instance: { } on } r && (Thing(on.Type) ?? (on.Type?.Name == "Entity" ? "Entity" : null)) is { } what)
		{
			string pre = $"let e_ = {E(on)};", n = r.Member.Name;
			if (n is "velocity" or "position") return new(pre, $"e_.{n}()", v => $"e_.put_{n}({v});");
			if (Parts.TryGetValue(n, out var part)) return new(pre, $"e_.part({part.X}, {part.Y})", v => $"e_.put_part({part.X}, {part.Y}, {v});");
			if (Derived(r, what, on, pre) is { } worked) return worked; if (n == "whoAmI") return new(pre, "e_.0", v => throw new Unknown(o, "a change of its slot"));
			if (Things[what].TryGetValue(n, out var f) || what != "Dust" && Common.TryGetValue(n, out f))
			{
				string field = what.ToLowerInvariant() + "::" + f.Item1; bool fraction = f.Item2 == 'f';
				string cast = Type(r.Type.Name == "DefenseStat" ? C.GetSpecialType(SpecialType.System_Int32) : r.Type, o); if (what == "Item" && !ItemChanges.Contains(n)) return new(pre, f.Item2 == 'b' ? $"e_.is({field})" : fraction ? $"e_.get({field})" : cast == "i32" ? $"e_.whole({field})" : $"(e_.whole({field}) as {cast})", v => throw new Unknown(o, "a change of an item's " + n)); return new(pre, f.Item2 == 'b' ? $"e_.is({field})" : fraction ? $"e_.get({field})" : cast == "i32" ? $"e_.whole({field})" : $"(e_.whole({field}) as {cast})", v => fraction ? $"e_.set({field}, {v});" : $"e_.put({field}, {v});");
			}
			if (WideOf(what, on, n, r.Type, o) is { } any) return any; throw new Unknown(o, $"{what}.{n}, which the port's mods cannot reach");
		}
		if (o is IArrayElementReferenceOperation inList && WidePart(inList) is { } listed) return listed; if (o is IMemberReferenceOperation { Instance: null } global && WideWorld(global.Member, global.Type, o) is { } everywhere2) return everywhere2;
		throw new Unknown(o, "a place that is not known");
	}
	static string Thing(ITypeSymbol t) => t?.ContainingNamespace?.ToDisplayString() == "Terraria" && t.Name is "Projectile" or "NPC" or "Player" or "Dust" or "Item" ? t.Name : null;

	// ---- Values

	/// Names the game did not know last time.
	public readonly HashSet<string> Strange = new();
	string Number(string of, string key) { if (Strange.Contains(key)) throw new Unknown(null, "the game does not know " + key); if (of is not ("ITEM" or "PROJECTILE" or "NPC" or "BUFF" or "SOUND" or "CLASS" or "TILE" or "WALL" or "MOUNT" or "PREFIX")) throw new Unknown(null, "a new kind of " + of.ToLowerInvariant()); if (key.StartsWith(Name + ":") && Gone.Contains(of.ToLowerInvariant() + ":" + key[(key.IndexOf(':') + 1)..])) throw new Unknown(null, "what is left out itself: " + key); string own = key.StartsWith(Name + ":") ? key[(Name.Length + 1)..] : key, n = "N_" + of + "_" + own.Replace(":", "__").ToUpperInvariant(); statics[n] = $"static {n}: Number = Number::new(names::{of}, \"{own}\");"; return n + ".get()"; }
	string E(IOperation o)
	{
		if (o is ILocalReferenceOperation { Local: var lost } && gone.Contains(lost)) throw new Unknown(o, "a value that is left out");
		if (o.Type?.Name is "SetFactory" or "NamedSetKey" && o is not IAssignmentOperation) return "The";
		if (o.Type?.Name is "PlayerDeathReason" or "DamageClass" && o is not IAssignmentOperation) return "The";
		if (o is IObjectCreationOperation { Type: INamedTypeSymbol { OriginalDefinition.SpecialType: SpecialType.System_Nullable_T }, Arguments: { Length: 1 } filled }) return $"Some({E(filled[0].Value)})";
		if (o.Type?.Name == "SoundStyle" && o is IMemberReferenceOperation { Member.IsStatic: true } && NoiseOf(o) is { } heard) return heard;
		if (o is IWithOperation { Type.Name: "SoundStyle" } other1)
		{
			var b1 = new StringBuilder($"{{ let mut n_ = {NoiseOf(other1.Operand) ?? E(other1.Operand)}; "); foreach (var x in other1.Initializer.Initializers) if (x is ISimpleAssignmentOperation { Target: IMemberReferenceOperation { Member.Name: var f1 } } y1) b1.Append(f1 switch { "Volume" => $"n_.1 = {E(y1.Value)}; ", "Pitch" => $"n_.2 = {E(y1.Value)}; ", "PitchVariance" => $"n_.2 += (next_float() - 0.5) * {E(y1.Value)}; ", _ => "" }); return b1.Append("n_ }").ToString();
		}
		if (o is IObjectCreationOperation { Type.Name: "StatModifier" } mods) return mods.Arguments.Length == 0 ? "1.0f32" : string.Join(" * ", mods.Arguments.OrderBy(x => x.Parameter.Ordinal).Take(2).Select(x => $"({E(x.Value)})")) is { } product ? $"({product})" : null;
		if (o is IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals } kinds && (kinds.LeftOperand.Type?.Name == "DamageClass" || Bare(kinds.LeftOperand).Type?.Name == "DamageClass")) return Bare(kinds.LeftOperand) is IMemberReferenceOperation { Member.Name: "DamageType", Instance: { } whose } && Thing(whose.Type) is "Projectile" or "Item" && (Value(kinds.RightOperand) as Named)?.Key is "Melee" or "Ranged" or "Magic" ? $"({E(((IMemberReferenceOperation)Bare(kinds.LeftOperand)).Instance)}.is({Thing(((IMemberReferenceOperation)Bare(kinds.LeftOperand)).Instance.Type).ToLowerInvariant()}::{((Named)Value(kinds.RightOperand)).Key.ToUpperInvariant()}) == {(kinds.OperatorKind == BinaryOperatorKind.Equals ? "true" : "false")})" : throw new Unknown(o, "a comparison of kinds of damage");
		if (o.Type?.SpecialType == SpecialType.System_Boolean && Settled(o) is { } settledSo) return settledSo ? "true" : "false";
		if (o.ConstantValue.HasValue && o.Type != null && o.ConstantValue.Value != null) return Literal(o.ConstantValue.Value, o.Type, o);
		if (inside?.Name == "SpawnChance" && o is IMemberReferenceOperation { Member.Name: "type", Instance: IPropertyReferenceOperation { Property.Name: "NPC" } } && Names.TryGetValue(Who, out string born)) return Number("NPC", born);
		if (o is IMemberReferenceOperation { Member: var other }) Ours(other, o); if (MoreValue(o) is { } more) return more;
		switch (o)
		{
			case IParenthesizedOperation p: return E(p.Operand);
			// `(T)(object)x`, where both are of one family: the same handle.
			case IConversionOperation { Operand: IConversionOperation { Type.SpecialType: SpecialType.System_Object } over, Type: { } wanted } when over.Operand.Type is { } had && Related(had, Meant(wanted)) && Family(had) != null: return E(over.Operand);
			case IConversionOperation c: return Converted(c);
			case ILocalReferenceOperation { Local: var hollow } when bare.Contains(hollow): throw new Unknown(o, "what was left out"); case ILocalReferenceOperation { Local: var rl } when refs.TryGetValue(rl, out var stands): return stands.Get;
			case ILocalReferenceOperation l: return Copied(Type(l.Type, o)) ? Id(l.Local.Name) : Id(l.Local.Name) + ".clone()";
			case IParameterReferenceOperation p: if (Nothing(p.Type)) throw new Unknown(o, "where something came from"); return (ByValue(p.Parameter) ? p.Parameter.Name == "_" && p.Parameter.ContainingSymbol is IMethodSymbol { MethodKind: not MethodKind.AnonymousFunction } ? "none_" : Id(p.Parameter.Name) : "(*" + Id(p.Parameter.Name) + ")") + (Copied(Type(p.Type, o)) ? "" : ".clone()");
			case IInstanceReferenceOperation { ReferenceKind: InstanceReferenceKind.PatternInput } when matched != null: return matched;
			case IInstanceReferenceOperation: return "me";
			case IUnaryOperation u: return u.OperatorKind switch { UnaryOperatorKind.Minus => u.Type.SpecialType is SpecialType.System_Int32 or SpecialType.System_Int64 ? $"{(u.Type.SpecialType == SpecialType.System_Int64 ? "0i64" : "0i32")}.wrapping_sub({E(u.Operand)})" : $"(-{E(u.Operand)})", UnaryOperatorKind.Plus => E(u.Operand), UnaryOperatorKind.Not or UnaryOperatorKind.BitwiseNegation => $"(!{E(u.Operand)})", _ => throw new Unknown(o, "this sign") };
			case IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals, LeftOperand: IConversionOperation { Type.SpecialType: SpecialType.System_Object } l1, RightOperand: IConversionOperation { Type.SpecialType: SpecialType.System_Object } r1 } same when Unboxed(l1) is { Type: { } lt9 } l9 && Unboxed(r1) is { Type: { } rt9 } r9 && Type(lt9, o) == Type(rt9, o): return $"({E(l9)} {(same.OperatorKind == BinaryOperatorKind.Equals ? "==" : "!=")} {E(r9)})";
			case IBinaryOperation { OperatorKind: BinaryOperatorKind.ConditionalAnd or BinaryOperatorKind.ConditionalOr } chain when Late(chain) is { } late: return late;
			case IBinaryOperation b: return Two(b.OperatorKind, E(b.LeftOperand), E(b.RightOperand), b.LeftOperand.Type, o);
			case IConditionalOperation c when c.Type != null && c.WhenFalse != null: return $"(if {E(c.Condition)} {{ {E(c.WhenTrue)} }} else {{ {E(c.WhenFalse)} }})";
			case IObjectCreationOperation n when n.Type.ToDisplayString() == "Microsoft.Xna.Framework.Vector2": return n.Arguments.Length == 2 ? $"V2({E(n.Arguments[0].Value)}, {E(n.Arguments[1].Value)})" : n.Arguments.Length == 1 ? $"{{ let v_ = {E(n.Arguments[0].Value)}; V2(v_, v_) }}" : "V2(0.0, 0.0)";
			case IDefaultValueOperation d: return $"<{Type(d.Type, o)}>::default()";
			case IInvocationOperation i: return Call(i);
			case IIncrementOrDecrementOperation u: { var p = P(u.Target); string next = $"o_ {(u.Kind == OperationKind.Increment ? "+" : "-")} {(Float(u.Type) ? "1.0" : "1")}"; return $"{{ {p.Pre} let o_ = {p.Get}; let n_ = {next}; {p.Set("n_")} {(u.IsPostfix ? "o_" : "n_")} }}"; }
			case ISimpleAssignmentOperation or ICompoundAssignmentOperation when Simple(((IAssignmentOperation)o).Target): return $"{{ {Do(o)} {E(((IAssignmentOperation)o).Target)} }}";
			case IObjectCreationOperation when Maybe(o) is { } inner: return $"Some({E(inner)})";
			case IArrayElementReferenceOperation a when a.ArrayReference is IFieldReferenceOperation { Field: { ContainingType.Name: "Main", Name: "npc" or "player" or "projectile" or "dust" } f }:
				if (f.Name == "dust" && Bare(a.Indices[0]) is ILocalReferenceOperation l2 && dusts.Contains(l2.Local) && !bare.Contains(l2.Local) && !gone.Contains(l2.Local)) return "Dust(" + Id(l2.Local.Name) + ")";
				return (f.Name == "npc" ? "Npc" : char.ToUpperInvariant(f.Name[0]) + f.Name[1..]) + "(" + E(a.Indices[0]) + ")";
			case IFieldReferenceOperation { Instance: null } f when f.Field.ContainingType.Name == "AmmoID" && Value(f) is int ammo: return ammo + "i32";
			case IFieldReferenceOperation { Instance: null, Field: { Name: "dedServ", ContainingType.Name: "Main" } }: return "(of_world(world::SIDE) == 2.0)";
			case IFieldReferenceOperation { Instance: null } f when Full(f.Field).StartsWith("Terraria.Main."): return OfWorld(f.Field.Name, f.Type, o);
			case IFieldReferenceOperation { Field: { Name: "X" or "Y", ContainingType.Name: "Vector2" } } v: return $"({E(v.Instance)}).{(v.Field.Name == "X" ? 0 : 1)}";
			case IMemberReferenceOperation { Member: { ContainingType.Name: "HitModifiers" or "HurtModifiers", Name: "HitDirection" or "PvP" or "Dodgeable" or "SuperArmor" or "CooldownCounter" } } hd: return hd.Member.Name switch { "HitDirection" => E(hd.Instance) + ".direction", "PvP" or "SuperArmor" => "false", "Dodgeable" => "true", _ => E(hd.Instance) + ".cooldown" }; case IMemberReferenceOperation { Member.ContainingType.Name: "HitInfo" or "HurtInfo" } h: return E(h.Instance) + "." + (h.Member.Name switch { "Damage" => "damage", "SourceDamage" => "before()", "Knockback" => "knock_back", "Crit" => "crit", "HitDirection" => "direction", "PvP" => "pvp", "CooldownCounter" => "cooldown", "Cancelled" => "cancel", _ => throw new Unknown(o, "this of a blow") });
			case IFieldReferenceOperation { Field: { ContainingType.Name: "DropAttemptInfo", Name: "npc" or "player" } } da: return E(da.Instance) + "." + da.Field.Name; case IFieldReferenceOperation { Field: { ContainingType.Name: "DropAttemptInfo", Name: "IsExpertMode" or "IsMasterMode" } } dm: return dm.Field.Name == "IsExpertMode" ? Is("EXPERT") : Is("MASTER");
			case IFieldReferenceOperation { Field.ContainingType.Name: "NPCSpawnInfo" } s: return s.Field.Name switch { "Player" => "player_", "SpawnTileX" => "x_", "SpawnTileY" => "y_", _ => SpawnInfo(s.Field.Name) ?? throw new Unknown(o, "this of a place where something appears") };
			case IPropertyReferenceOperation p:
				string full = Full(p.Property);
				switch (full)
				{
					case "Microsoft.Xna.Framework.Vector2.Zero": return "V2(0.0, 0.0)"; case "Microsoft.Xna.Framework.Vector2.One": return "V2(1.0, 1.0)"; case "Microsoft.Xna.Framework.Vector2.UnitX": return "V2(1.0, 0.0)"; case "Microsoft.Xna.Framework.Vector2.UnitY": return "V2(0.0, 1.0)";
					case "Terraria.Main.LocalPlayer": return "Player(tmod_rt::me())"; case "Terraria.Main.MouseWorld": return "{ let c_ = Player(tmod_rt::me()).cursor(); V2(c_.0, c_.1) }";
					case "Terraria.Entity.Size": return E(p.Instance) + ".size()"; case "Terraria.Entity.Hitbox": return E(p.Instance) + ".hitbox()";
				}
				if (p.Property.Name == "Type" && Value(p) is Named found) return Number(((IInvocationOperation)Bare(p.Instance)).TargetMethod.TypeArguments[0].Name[3..].ToUpperInvariant(), found.Key);
				if (full.StartsWith("Terraria.Main.")) return OfWorld(p.Property.Name, p.Type, o);
				if (p.Property.Name == "NPC" && inside.Name == "SpawnChance" && Bare(p.Instance ?? p) is IInstanceReferenceOperation) throw new Unknown(o, "the creature before it is there"); if (p.Property.Name is "Projectile" or "NPC" or "Player" && p.Property.ContainingNamespace.ToDisplayString() == "Terraria.ModLoader" && Bare(p.Instance) is IInstanceReferenceOperation) return "me";
				if (p.Property.Name == "Type" && Bare(p.Instance) is IInstanceReferenceOperation && Names.TryGetValue(Who, out string mine)) return Number(Kind(Who)[3..].ToUpperInvariant(), mine);
				if (Real(p) is IPropertySymbol { GetMethod: { DeclaringSyntaxReferences.Length: > 0 } get } real && !Auto(real)) return Own(get, p.Instance, p.Arguments.Select(x => E(x.Value)).ToArray(), o);
				break;
		}
		if (o is IFieldReferenceOperation or IPropertyReferenceOperation or IArrayElementReferenceOperation or IInvocationOperation) { var p = P(o); return p.Pre == "" ? p.Get : $"{{ {p.Pre} {p.Get} }}"; }
		throw new Unknown(o, "this kind of code (" + o.Kind + ")");
	}
	/// A place that is the same one when it is looked up again.
	bool Simple(IOperation o) { o = Bare(o); return o is ILocalReferenceOperation or IParameterReferenceOperation or IInstanceReferenceOperation || o is IMemberReferenceOperation m && (m.Instance == null || Simple(m.Instance)); }
	string OfWorld(string name, ITypeSymbol t, IOperation o)
	{
		if (Most.TryGetValue(name, out string most) && most != "") return most + "i32"; if (!World.TryGetValue(name, out string w)) return Bare(o) is IMemberReferenceOperation g && WideWorld(g.Member, t, o) is { } any ? any.Get : throw new Unknown(o, "Main." + name); string v = $"of_world(world::{w})"; return Type(t, o) switch { "bool" => $"({v} != 0.0)", "f32" => v, var n => $"({v} as {n})" };
	}
	string Two(BinaryOperatorKind k, string a, string b, ITypeSymbol t, IOperation at)
	{
		if (t?.ToDisplayString() is { } n && !(n is "Microsoft.Xna.Framework.Vector2" or "Microsoft.Xna.Framework.Point" or "Microsoft.Xna.Framework.Vector3" or "Microsoft.Xna.Framework.Vector4") && !(k is BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals && Type(t, at) != null) && !(k == BinaryOperatorKind.Multiply && n == "Microsoft.Xna.Framework.Color") && t.SpecialType == SpecialType.None && t.TypeKind != TypeKind.Enum && t.Name != "DefenseStat" && t.Name != "StatModifier") throw new Unknown(at, "a sum or comparison of " + n);
		string s = k switch { BinaryOperatorKind.Add => "+", BinaryOperatorKind.Subtract => "-", BinaryOperatorKind.Multiply => "*", BinaryOperatorKind.Divide => "/", BinaryOperatorKind.Remainder => "%", BinaryOperatorKind.And => "&", BinaryOperatorKind.Or => "|", BinaryOperatorKind.ExclusiveOr => "^", BinaryOperatorKind.LeftShift => "<<", BinaryOperatorKind.RightShift => ">>",
			BinaryOperatorKind.ConditionalAnd => "&&", BinaryOperatorKind.ConditionalOr => "||", BinaryOperatorKind.Equals => "==", BinaryOperatorKind.NotEquals => "!=", BinaryOperatorKind.LessThan => "<", BinaryOperatorKind.LessThanOrEqual => "<=", BinaryOperatorKind.GreaterThan => ">", BinaryOperatorKind.GreaterThanOrEqual => ">=", _ => throw new Unknown(at, "this sum") };
		if (t?.SpecialType == SpecialType.System_String && s is not ("==" or "!=")) throw new Unknown(at, "a text put together"); if (s is "<<" or ">>") return $"({a}).wrapping_sh{(s == "<<" ? "l" : "r")}({b} as u32)"; if (t?.Name == "DefenseStat" && s is ("*" or "/")) return $"((({a}) as f32 {s} ({b}) as f32) as i32)"; return $"({a} {s} {b})";
	}
	HashSet<ISymbol> overridden;
	/// Whether a class of the mod puts its own in the place of this method.
	bool Overridden(IMethodSymbol m)
	{
		if (overridden == null)
		{
			overridden = new(SymbolEqualityComparer.Default); void In(INamespaceOrTypeSymbol n) { foreach (var x in n.GetMembers()) { if (x is INamespaceOrTypeSymbol t) In(t); else if (x is IMethodSymbol { IsOverride: true } o) for (var b = o.OverriddenMethod; b != null; b = b.OverriddenMethod) overridden.Add(b.OriginalDefinition); } } In(C.Assembly.GlobalNamespace);
		}
		return overridden.Contains(m.OriginalDefinition);
	}
	string Converted(IConversionOperation c)
	{
		if (MakingOf(c.Type) != null && c.Type.DeclaringSyntaxReferences.Length == 0 && AsMade(c.Operand) is { } step) return step;
		// `shot.ModProjectile as Bolt`.
		if (Bare(c.Operand) is IPropertyReferenceOperation { Property: { Name: "ModProjectile" or "ModNPC", ContainingType.Name: "Projectile" or "NPC" }, Instance: { } holder } && Meant(c.Type) is INamedTypeSymbol { IsAbstract: false } sort && Kind(sort) is "ModProjectile" or "ModNPC") return Young(sort, E(holder));
		if (!c.IsTryCast && c.OperatorMethod == null && (c.Type?.TypeKind == TypeKind.Interface || c.Operand.Type?.TypeKind == TypeKind.Interface) && c.Operand.Type != null && Related(c.Type, c.Operand.Type)) return E(c.Operand); if (c.IsTryCast && Related(c.Type, c.Operand.Type)) return Cast(c.Operand, c.Type); if (c.Operand.ConstantValue is { HasValue: true, Value: null } && c.Type.IsReferenceType) return Empty(c.Type, c); if (c.OperatorMethod != null && c.Operand.Type.Name != "DefenseStat") throw new Unknown(c, "a conversion of the mod's or tModLoader's own"); if (c.OperatorMethod != null) return E(c.Operand);
		if (c.Type is INamedTypeSymbol { OriginalDefinition.SpecialType: SpecialType.System_Nullable_T } n) return c.Operand.ConstantValue is { HasValue: true, Value: null } ? "None" : SymbolEqualityComparer.Default.Equals(n, c.Operand.Type) ? E(c.Operand) : c.Operand.Type is { SpecialType: >= SpecialType.System_SByte and <= SpecialType.System_Double } small && !SymbolEqualityComparer.Default.Equals(small, n.TypeArguments[0]) ? $"Some(({E(c.Operand)}) as {Type(n.TypeArguments[0], c)})": $"Some({E(c.Operand)})";
		if (c.Type.Name is "Entity" && Thing(c.Operand.Type) != null) return $"Body::from({E(c.Operand)})"; if (c.Operand.Type?.Name == "Entity" && Thing(c.Type) != null) return $"({E(c.Operand)}).into()"; if (Thing(c.Type) != null) return E(c.Operand); string to = Type(c.Type, c), from = Type(c.Operand.Type, c); if (to == from) return E(c.Operand); if (Head(to) == "List" && Head(from) is "Set" or "Queue" or "Dict") return $"List::of(({E(c.Operand)}).all())"; if (from == "char" && !Float(c.Type)) return $"({E(c.Operand)} as u32 as {to})";
		if (Head(to) is "List" or "Str" or "The" || to == "char" || to == "bool" || from == "bool" || to is "V2" || from is "V2") throw new Unknown(c, "this conversion"); return $"({E(c.Operand)} as {to})";
	}

	// ---- Calls

	static bool ByValue(IParameterSymbol p) => p.RefKind is RefKind.None or RefKind.In or RefKind.RefReadOnlyParameter;
	string Own(IMethodSymbol m, IOperation on, string[] args, IOperation at)
	{
		if (m.IsGenericMethod) m = m.OriginalDefinition.Construct(m.TypeArguments.Select(Meant).ToArray()); if (Sole(m.ContainingType) && !m.IsStatic && m.MethodKind != MethodKind.Constructor) return OfSole(m, on, args, at);
		// One of a family: which body it is, its class says.
		if (!m.IsStatic && m.MethodKind != MethodKind.Constructor && Family(m.ContainingType) != null)
		{
			string its = on == null || on.Syntax is BaseExpressionSyntax || Bare(on) is IInstanceReferenceOperation ? "me.clone()" : E(on); Made one = (m.IsVirtual || m.IsOverride || m.IsAbstract) && on?.Syntax is not BaseExpressionSyntax ? BodyOf(m, at) : null; one ??= Translate(m.IsAbstract ? throw new Unknown(at, "a method without code") : m);
			if (one.Error == null) now.Needs.Add(one); else throw new Unknown(at, "it needs " + Where(m) + " (" + one.Error + ")"); return $"{one.Name}({string.Join(", ", new[] { its }.Concat(args))})";
		}
		string who = m.IsStatic || Me(m) == null ? null : on == null || on.Syntax is BaseExpressionSyntax ? "me" : E(on); if (who != null && Bare(on ?? at) is not IInstanceReferenceOperation && m.IsAbstract) throw new Unknown(at, "a method of another one");
		if ((m.IsVirtual || m.IsOverride || m.IsAbstract) && !m.IsStatic && on?.Syntax is not BaseExpressionSyntax)
		{
			if (on == null || Bare(on) is IInstanceReferenceOperation) { if (Own(Who, m.Name, x => x.Parameters.Length == m.Parameters.Length) is { } last) m = last; }
			else if (Overridden(m)) throw new Unknown(at, "a method of another one");
		}
		var d = Translate(m, on == null || Bare(on) is IInstanceReferenceOperation ? Who : null); if (d.Error == null) now.Needs.Add(d); else throw new Unknown(at, "it needs " + Where(m) + " (" + d.Error + ")"); return d.Name + "(" + string.Join(", ", (who != null && m.MethodKind != MethodKind.Constructor ? new[] { who } : Array.Empty<string>()).Concat(args)) + ")";
	}
	string Me(IMethodSymbol m) => m.IsStatic ? null : Kind(m.ContainingType) switch { "ModProjectile" => "Projectile", "ModNPC" => "Npc", "ModPlayer" => "Player", "ModType" when Sole(m.ContainingType) => "Sole", "GlobalNPC" when PerEntity(m.ContainingType) => "Npc", "GlobalProjectile" when PerEntity(m.ContainingType) => "Projectile", null when IsOwn(m.ContainingType) => OwnType(m.ContainingType), _ => null };
	static string Pair(string v) => $"{{ let v_ = {v}; (v_.0, v_.1) }}";
	/// The file of a new SoundStyle, the first where there are several.
	Named FileOf(IObjectCreationOperation c) => c.Arguments.Length > 0 && c.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => Value(x.Value)).FirstOrDefault() is string s && s.StartsWith(Mod.Name + "/") ? s[(Mod.Name.Length + 1)..] is var p && new[] { ".ogg", ".wav", ".mp3" }.Any(e => Mod.Files.TryGetValue(p + e, out _)) ? Sound(p) : new[] { "1", "0" }.Where(n => new[] { ".ogg", ".wav", ".mp3" }.Any(e => Mod.Files.TryGetValue(p + n + e, out _))).Select(n => Sound(p + n)).FirstOrDefault() : null;
	/// A sound, perhaps with a volume or pitch of its own.
	(string Number, string Volume, string Pitch)? SoundOf(IOperation o)
	{
		o = Bare(Maybe(o) ?? o); if (Value(o) is Named n) return (Number("SOUND", n.Key), "1.0", "0.0");
		if (o is IInvocationOperation { TargetMethod.Name: "WithVolumeScale" or "WithPitchOffset" } c) { var on = SoundOf(c.Instance); return on is not { } s ? null : c.TargetMethod.Name == "WithVolumeScale" ? (s.Number, $"({s.Volume} * {E(c.Arguments[0].Value)})", s.Pitch) : (s.Number, s.Volume, $"({s.Pitch} + {E(c.Arguments[0].Value)})"); }
		if (o is IMemberReferenceOperation { Member: { IsStatic: true, DeclaringSyntaxReferences.Length: 1 } held } && o.Type?.Name == "SoundStyle" && deep < 8) { var d = held.DeclaringSyntaxReferences[0].GetSyntax(); var first = d switch { VariableDeclaratorSyntax { Initializer.Value: { } v } => v, PropertyDeclarationSyntax { ExpressionBody: { } x } => x.Expression, PropertyDeclarationSyntax { Initializer: { } x } => x.Value, _ => null }; if (first == null) return null; deep++; try { return Model(first.SyntaxTree).GetOperation(first) is { } begins ? SoundOf(begins) : null; } finally { deep--; } }
		if (o is IObjectCreationOperation { Type.Name: "SoundStyle", Initializer: { } parts } made && FileOf(made) is { } file)
		{
			(string Number, string Volume, string Pitch) b2 = (Number("SOUND", file.Key), "1.0", "0.0"); foreach (var x in parts.Initializers) if (x is ISimpleAssignmentOperation { Target: IMemberReferenceOperation { Member.Name: var f2 } } y) { if (f2 == "Volume") b2.Volume = E(y.Value); else if (f2 == "Pitch") b2.Pitch = E(y.Value); else if (f2 == "PitchVariance") b2.Pitch = $"({b2.Pitch} + (next_float() - 0.5) * {E(y.Value)})"; } return b2;
		}
		if (o is IObjectCreationOperation { Type.Name: "SoundStyle", Initializer: null } plain && FileOf(plain) is { } only) return (Number("SOUND", only.Key), "1.0", "0.0");
		if (o is IWithOperation w && SoundOf(w.Operand) is { } b)
		{
			foreach (var x in w.Initializer.Initializers)
				if (x is ISimpleAssignmentOperation { Target: IMemberReferenceOperation { Member.Name: var f } } y) { if (f == "Volume") b.Volume = E(y.Value); else if (f == "Pitch") b.Pitch = E(y.Value); else if (f == "PitchVariance") b.Pitch = $"({b.Pitch} + (next_float() - 0.5) * {E(y.Value)})"; else if (f != "MaxInstances" && f != "SoundLimitBehavior") return null; }
			return b;
		}
		return null;
	}
	/// A sound as one value; null: nothing is known of it.
	string NoiseOf(IOperation o)
	{
		var b = Bare(Maybe(o) ?? o); if (SoundOf(b) is { } s) return $"Noise({s.Number}, {s.Volume}, {s.Pitch})"; if (b is ILocalReferenceOperation or IParameterReferenceOperation or IConditionalOperation or IInvocationOperation || b is IMemberReferenceOperation { Member.IsStatic: false }) return b.Type?.Name == "SoundStyle" ? E(b) : null; return null;
	}
	string Call(IInvocationOperation i)
	{
		if (i.TargetMethod.MethodKind == MethodKind.LocalFunction) return Within(i); if (ThingValue(i) is { } thing) return thing; if (Spark(i) is { } flies) return flies; Ours(i.TargetMethod, i); if (i.TargetMethod.MethodKind == MethodKind.DelegateInvoke && DrawnCall(i) is { } drawn) return drawn; var m = i.TargetMethod.ReducedFrom ?? i.TargetMethod; var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToArray(); string f = m.Name, c = m.ContainingType.Name, k = m.ContainingType.ToDisplayString();
		if (HouseCall(i, m, a) is { } house) return house; if (m.DeclaringSyntaxReferences.Length > 0 && m.ReturnsVoid && m.IsStatic && Body(m) is { } wet && wet.Descendants().OfType<IInvocationOperation>().Select(x => x.TargetMethod.Name).ToHashSet() is var calls && calls.Contains("worldGenTilesIgnoreWater") && calls.Contains("QuickWater") && calls.Contains("UpdateLiquid")) return "settle_water()";
		if (f == "SpawnBossBetter" && a.Length == 7 && m.DeclaringSyntaxReferences.Length > 0 && (Bare(a[2]).ConstantValue is { HasValue: true, Value: null } || Bare(a[2]).Type?.Name == "ExactPositionBossSpawnContext")) return $"{{ let b_ = Npc::new({Pair(E(a[0]))}, {E(a[1])}, [{E(a[3])}, {E(a[4])}, {E(a[5])}, {E(a[6])}]); if b_.active() {{ tell_all(&(name_of(names::NPC, b_.kind(), false) + \" has awoken!\"), Rgb(175, 75, 255, 255).whole()); }} b_ }}";
		if (m.DeclaringSyntaxReferences.Length > 0) 
		{
			// What stands behind a `ref` is looked up before and written back after.
			var before = new StringBuilder(); var after = new StringBuilder(); var given = new string[a.Length]; int k2 = 0; 
			for (int n = 0; n < a.Length; n++) if (Nothing(m.Parameters[n].Type)) continue; else if (ByValue(m.Parameters[n])) given[n] = E(a[n]); else { var p = P(a[n]); string v = "r" + n + "_"; if (++k2 > 1 && p.Pre != "") { int k3 = k2; string Own2(string x) => Regex.Replace(x, @"\b(e|slot|p|i)_\b", $"${{1}}{k3}_"); if (p.Pre.Count(x => x == '=') != 1) throw new Unknown(i, "more than one place given to a method"); var p0 = p; p = new(Own2(p0.Pre), Own2(p0.Get), v9 => Own2(p0.Set(v9))); } before.Append($"{p.Pre} let mut {v} = {p.Get}; "); after.Append(p.Set(v) + " "); given[n] = "&mut " + v; }
			string call = Own(m, i.Instance, given.Where(x => x != null).ToArray(), i); return before.Length == 0 ? call : $"{{ {before}let back_ = {call}; {after}back_ }}";
		}
		if (MoreCall(i) is { } more) return more; string A(int n) => E(a[n]); string On() => E(i.Instance); string Lib(string rust) => $"({A(0)}).{rust}()";
		if (k is "System.Math" or "System.MathF" or "Microsoft.Xna.Framework.MathHelper")
			switch (f)
			{
				case "Sqrt" or "Sin" or "Cos" or "Tan" or "Asin" or "Acos" or "Atan" or "Exp" or "Floor": return Lib(f.ToLowerInvariant()); case "Ceiling": return Lib("ceil"); case "Abs": return Float(a[0].Type) ? Lib("abs") : Lib("wrapping_abs"); case "Round" when a.Length == 1: return Lib("round_ties_even");
				case "Sign": return Float(a[0].Type) ? $"{{ let v_ = {A(0)}; (v_ > 0.0) as i32 - (v_ < 0.0) as i32 }}" : Lib("signum"); case "Atan2": return $"({A(0)}).atan2({A(1)})"; case "Pow": return $"({A(0)}).powf({A(1)})"; case "Min" or "Max": return $"({A(0)}).{f.ToLowerInvariant()}({A(1)})";
				case "Clamp" when a[0].Type.SpecialType == SpecialType.System_Single: return $"clamp({A(0)}, {A(1)}, {A(2)})"; case "Clamp" when !Float(a[0].Type): return $"({A(0)}).max({A(1)}).min({A(2)})"; case "Lerp": return $"lerp({A(0)}, {A(1)}, {A(2)})"; case "ToRadians": return $"({A(0)} * 0.017453292f32)"; case "ToDegrees": return $"({A(0)} * 57.29578f32)"; case "WrapAngle": return $"wrap_angle({A(0)})"; case "Distance": return $"({A(0)} - {A(1)}).abs()";
			}
		if (k == "Microsoft.Xna.Framework.Vector2")
			switch (f)
			{
				case "Length": return On() + ".length()"; case "LengthSquared": return On() + ".length_squared()"; case "Distance": return $"({A(0)} - {A(1)}).length()"; case "DistanceSquared": return $"({A(0)} - {A(1)}).length_squared()"; case "Dot": return $"({A(0)}).dot({A(1)})"; case "Lerp": return $"({A(0)}).lerp({A(1)}, {A(2)})"; case "Normalize" when a.Length == 1: return $"({A(0)}).normal()";
			}
		if (k is "Terraria.Utils" or "Terraria.Utilities.UnifiedRandom")
			switch (f)
			{
				case "Next" when a.Length == 2 && a[1].Type.SpecialType != SpecialType.System_Int32: return $"{{ let l_ = {A(1)}; l_.at(random_below(l_.count())) }}"; case "Next": return a.Length == 0 ? "next()" : a.Length == 1 ? $"random_below({A(0)})" : $"between({A(0)}, {A(1)})"; case "NextDouble": return "next_double()"; case "NextBool": return a.Length == 1 ? "(random_below(2) == 0)" : a.Length == 2 ? $"(random_below({A(1)}) == 0)" : $"{{ let v_ = {A(1)}; random_below({A(2)}) < v_ }}";
				case "NextFloat": return a.Length == 1 ? "next_float()" : a.Length == 2 ? $"(next_float() * {A(1)})" : $"{{ let a_ = {A(1)}; let b_ = {A(2)}; next_float() * (b_ - a_) + a_ }}"; case "NextVector2Unit": return $"unit({A(1)}, {A(2)})"; case "NextVector2Circular": return $"circular({A(1)}, {A(2)})"; case "NextVector2CircularEdge": return $"(unit(0.0, std::f32::consts::TAU) * V2({A(1)}, {A(2)}))";
				case "SafeNormalize": return $"({A(0)}).safe_normal({A(1)})"; case "ToRotation": return $"({A(0)}).angle()"; case "ToRotationVector2": return $"angled({A(0)})"; case "RotatedBy": return $"({A(0)}).turned({A(1)}, {A(2)})"; case "RotatedByRandom": return $"{{ let v_ = {A(0)}; let m_: f64 = {A(1)}; v_.turned(next_double() * m_ - next_double() * m_, V2(0.0, 0.0)) }}"; case "DirectionTo": return $"{{ let v_ = {A(0)}; ({A(1)} - v_).normal() }}"; case "Distance": return $"({A(0)} - {A(1)}).length()";
			}
		if (k == "Terraria.Entity" && (Thing(i.Instance?.Type) != null || i.Instance?.Type?.Name == "Entity"))
			switch (f) { case "Distance": return $"({On()}.part(0.5, 0.5) - {A(0)}).length()"; case "DistanceSQ": return $"({On()}.part(0.5, 0.5) - {A(0)}).length_squared()"; case "DirectionTo": return $"({A(0)} - {On()}.part(0.5, 0.5)).normal()"; case "DirectionFrom": return $"({On()}.part(0.5, 0.5) - {A(0)}).normal()"; }
		switch (c + "." + f)
		{
			case "ModContent.ItemType" or "ModContent.ProjectileType" or "ModContent.NPCType" or "ModContent.BuffType" or "ModContent.TileType" or "ModContent.WallType" when Value(i) is Named n: return Number(f[..^4].ToUpperInvariant(), n.Key);
			case "NPC.TargetClosest": return $"{{ {On()}.target({A(0)}); }}"; case "NPC.AddBuff" or "Player.AddBuff": return $"{On()}.add_buff({A(0)}, {A(1)})"; case "Player.Heal": return $"{On()}.heal({A(0)})"; case "Projectile.Kill": return $"{On()}.kill()";
			case "NPC.AnyNPCs": return $"(npcs_of({A(0)}) > 0)"; case "NPC.CountNPCS": return $"npcs_of({A(0)})"; case "NPC.CanBeChasedBy": return $"{On()}.can_be_chased({(a.Length > 1 ? A(1) : "false")})";
			case "NPC.NewNPC": return $"Npc::new(({A(1)} as f32, {A(2)} as f32), {A(3)}, [{A(5)}, {A(6)}, {A(7)}, {A(8)}])" is var born0 ? Young(KindOf(a[3]), born0, true) + ".0" : null;
			case "Projectile.NewProjectile" or "Projectile.NewProjectileDirect":
				int x = a.Length == 12 ? 2 : 0; string at = x > 0 ? $"({A(1)}, {A(2)})" : Pair(A(1)), by = x > 0 ? $"({A(3)}, {A(4)})" : Pair(A(2)); bool third = Value(a[^1]) is not (0f or 0);
				string shot = Kind(inside.ContainingType) == "ModNPC" ? $"me.shoot({at}, {by}, {A(3 + x)}, {A(4 + x)}, {A(5 + x)}, [{A(7 + x)}, {A(8 + x)}])" : $"Projectile::new({(Value(a[6 + x]) is -1 ? "tmod_rt::me()" : A(6 + x))}, {at}, {by}, {A(3 + x)}, {A(4 + x)}, {A(5 + x)}, [{A(7 + x)}, {A(8 + x)}])"; if (third) shot = $"third({shot}, {A(a.Length - 1)})"; shot = Young(KindOf(a[3 + x]), shot, true); return f.EndsWith("Direct") ? shot : shot + ".0";
			case "Dust.NewDust" or "Dust.NewDustDirect": if (Bare(a[7]) is not IDefaultValueOperation && !(a[7].ConstantValue.HasValue)) Report.Note(Where(inside), "the color of its dust is left out where it has one"); return $"Dust::new({Pair(A(0))}, ({A(1)}, {A(2)}), {A(3)}, ({A(4)}, {A(5)}), {A(6)}, {A(8)}){(f == "NewDust" ? ".0" : "")}"; case "Dust.NewDustPerfect": return $"dust_at({A(0)}, {A(1)}, {(a[2].ConstantValue is { HasValue: true, Value: null } || a[2] is IDefaultValueOperation ? "None" : A(2))}, {A(3)}, {A(5)})";
			case "Lighting.AddLight" when a.Length == 4 && a[0].Type.Name == "Vector2": return $"add_light({Pair(A(0))}, [{A(1)}, {A(2)}, {A(3)}])"; case "Lighting.AddLight" when a.Length == 5: return $"add_light((({A(0)} * 16 + 8) as f32, ({A(1)} * 16 + 8) as f32), [{A(2)}, {A(3)}, {A(4)}])";
			case "Lighting.AddLight" when Bare(a[1]) is IObjectCreationOperation { Type.Name: "Vector3", Arguments: { Length: 3 } v }: return $"add_light({Pair(A(0))}, [{E(v[0].Value)}, {E(v[1].Value)}, {E(v[2].Value)}])";
			case "SoundEngine.PlaySound" when SoundOf(a[0]) is { } s: return $"play({s.Number}, {(a[1].ConstantValue is { HasValue: true, Value: null } || a[1] is IDefaultValueOperation ? "Player(tmod_rt::me()).centre()" : "{ let v_ = " + E(Maybe(a[1]) ?? Bare(a[1])) + "; (v_.0, v_.1) }")}, {s.Volume}, {s.Pitch})";
			case "Collision.CanHitLine" or "Collision.CanHit" when a.Length == 6: return $"{{ let a_ = {A(0)}; let b_ = {A(3)}; sees((a_.0 + ({A(1)} / 2) as f32, a_.1 + ({A(2)} / 2) as f32), (b_.0 + ({A(4)} / 2) as f32, b_.1 + ({A(5)} / 2) as f32)) }}";
			case "Main.NewText" when Bare(a[0]).ConstantValue is { HasValue: true, Value: string t }: return $"announce({Table.Text(t)}, [{A(1)} as i32, {A(2)} as i32, {A(3)} as i32])";
		}
		if (Known2(i, m, a, f, c, k) is { } wider) return wider; throw new Unknown(i, k + "." + f + ", which is not known");
	}

	// ---- Statements

	string S1(IOperation o) => o is IExpressionStatementOperation && System.Text.RegularExpressions.Regex.Match(o.Syntax.ToString(), @"^(\w+)\.ApplyScalingForcedCrit\(") is { Success: true } sure ? Id(sure.Groups[1].Value) + ".crit = Some(true); " + Id(sure.Groups[1].Value) + ".crit_damage += Player(tmod_rt::me()).whole(player::RANGED_CRIT) as f32 * 0.02;\n" : (o is IExpressionStatementOperation or IVariableDeclarationGroupOperation or IConditionalOperation or IReturnOperation or IWhileLoopOperation or ISwitchOperation ? Hoisted(o) : "") + Said(o);
	string Said(IOperation o)
	{
		switch (o)
		{
			case null or IEmptyOperation or ILocalFunctionOperation: return ""; case var hollow when Hollow(hollow): return ""; case IUsingOperation { Resources: IInvocationOperation { TargetMethod: { Name: "Scope" } } target9 } lease when target9.DescendantsAndSelf().Any(x => x.Type?.Name == "RenderTargetLease"): return S(lease.Body);
			case IBlockOperation b when b.Operations.Any(x => x is ILabeledOperation): return Jumping(b); case ILabeledOperation l: return S(l.Operation); case IBlockOperation b: return "{\n" + string.Concat(b.Operations.Select(S)) + "}\n";
			case ITryOperation t: Report.Note(Where(inside), "what goes wrong within its `try` is not caught"); return S(t.Body) + (t.Finally == null ? "" : S(t.Finally));
			case IExpressionStatementOperation { Operation: IEventAssignmentOperation { Adds: true, EventReference: IEventReferenceOperation { Event.Name: "ModifyHurtInfo" or "ModifyHitInfo" }, HandlerValue: { } later1 } }:
			{
				var f1 = Bare(later1); if (f1 is IDelegateCreationOperation d1) f1 = Bare(d1.Target); if (f1 is not IMethodReferenceOperation { Method: { DeclaringSyntaxReferences.Length: > 0 } g1 } r1) throw new Unknown(o, "a function that is written in its place");
				return g1.IsStatic ? $"after_blow(move |h_| {{ {Own(g1, null, new[] { "h_" }, o)}; }});\n" : $"after_blow(move |h_| {{ {Own(g1, r1.Instance, new[] { "h_" }, o)}; }});\n";
			}
			case IExpressionStatementOperation { Operation: IConditionalAccessOperation { WhenNotNull: IInvocationOperation { TargetMethod: { Name: "Call", ContainingType.Name: "Mod" } } } }: return ""; case IExpressionStatementOperation e: return Idle(e.Operation) || Bare(e.Operation) is IObjectCreationOperation { Type.Name: "Vector2" or "Point" or "Rectangle" } ? "" : Do(e.Operation);
			case IVariableDeclarationGroupOperation g:
				return string.Concat(g.Declarations.SelectMany(d => d.Declarators).Select(d =>
				{
					var v = d.GetVariableInitializer()?.Value; if (Nothing(d.Symbol.Type)) return ""; if (d.Symbol.IsRef && v != null) return RefVariable(d.Symbol, v); if (v != null && Bare(v) is IInvocationOperation { TargetMethod: { Name: "NewDust", ContainingType.Name: "Dust" } }) dusts.Add(d.Symbol);
					if (raised.Contains(d.Symbol)) return v == null ? "" : $"{Id(d.Symbol.Name)} = {E(v)};\n";
					return $"let mut {Id(d.Symbol.Name)}: {Type(d.Symbol.Type, d)} = {(v == null ? Thing(d.Symbol.Type) is { } t ? Type(d.Symbol.Type, d) + "(0)" : "Default::default()" : E(v))};\n";
				}));
			// An event of the mod for other mods, which nobody listens to.
			case IConditionalOperation { Condition: IBinaryOperation { OperatorKind: BinaryOperatorKind.NotEquals } full } none when Bare(full.LeftOperand) is IEventReferenceOperation { Event: { IsStatic: true, DeclaringSyntaxReferences.Length: > 0 } heard } && !C.SyntaxTrees.Any(t => t.GetText().ToString().Contains(heard.Name + " +=")): return none.WhenFalse == null ? "" : S(none.WhenFalse);
			case IThrowOperation thrown when thrown.Type == null: return $"trs_mod::throw(\"{(thrown.Exception == null ? "again" : Bare(thrown.Exception).Type?.Name)}\");\n";
			case IConditionalOperation c when Settled(c.Condition) is { } known: return known ? S(c.WhenTrue) : c.WhenFalse == null ? "" : S(c.WhenFalse);
			case IConditionalOperation c when Later(c) is { } later: return later;
			case IConditionalOperation c: return $"if {E(c.Condition)} {Block(c.WhenTrue)}{(c.WhenFalse != null ? " else " + Block(c.WhenFalse) : "")}\n";
			case IReturnOperation { Kind: OperationKind.YieldReturn, ReturnedValue: { } next }: return $"yield_.add({E(next)});\n"; case IReturnOperation { Kind: OperationKind.YieldBreak }: return "return yield_;\n";
			case IReturnOperation r when leave != null: return r.ReturnedValue == null ? $"break {leave};\n" : r.ReturnedValue.Type?.SpecialType == SpecialType.System_Void ? Do(r.ReturnedValue) + $"break {leave};\n" : $"break {leave} {E(r.ReturnedValue)};\n";
			case IReturnOperation r: return r.ReturnedValue == null ? "return;\n" : r.ReturnedValue.Type?.SpecialType == SpecialType.System_Void ? Do(r.ReturnedValue) + "return;\n" : "return " + E(r.ReturnedValue) + ";\n";
			case IForLoopOperation f: return "{\n" + string.Concat(f.Before.Select(S)) + Loop(f, f.Condition, true, string.Concat(f.AtLoopBottom.Select(S))) + "}\n";
			case IUsingOperation u: return "{\n" + S(u.Resources) + S(u.Body) + "}\n"; case IWhileLoopOperation { ConditionIsUntil: false } w: return Loop(w, w.Condition, w.ConditionIsTop, "");
			case IForEachLoopOperation e:
				string name = Bare(e.Collection) switch { IFieldReferenceOperation { Field: { ContainingType.Name: "Main", Name: var n } } => n, IPropertyReferenceOperation { Property: { ContainingType.Name: "Main", Name: var n } } => n, _ => null };
				string all = name switch { "npc" => "npcs()", "player" => "players()", "projectile" => "projectiles()", "item" => "world_items()", "ActiveNPCs" => "npcs().filter(|n| n.active())", "ActivePlayers" => "players().filter(|n| n.active())", "ActiveProjectiles" => "projectiles().filter(|n| n.active())", _ => IsList(Bare(e.Collection).Type) || Head(Type(Bare(e.Collection).Type, e)) is "List" or "Queue" or "Set" or "Dict" ? "mut" : throw new Unknown(e, "going through this list") }; bool listed = all == "mut"; if (listed) all = E(Bare(e.Collection)) + (IsList(Bare(e.Collection).Type) ? $".{Id("f_AllOfIt")}()" : "") + ".all()";
				if (e.LoopControlVariable is not IVariableDeclaratorOperation v2) throw new Unknown(e, "this loop"); string l3 = Label(e); return $"{l3}: for {(listed ? "mut " : "")}{Id(v2.Symbol.Name)} in {all} {Block(e.Body)}\n";
			case IBranchOperation j when jumps.TryGetValue(j.Target, out string to): return to + ";\n";
			// To a place where only a `break` stands: that `break`, from here.
			case IBranchOperation { BranchKind: BranchKind.GoTo } far when Labeled(far) is IBranchOperation { BranchKind: BranchKind.Break } then && jumps.TryGetValue(then.Target, out string out1): return out1 + ";\n";
			case ISwitchOperation s:
				string end = "'l" + ++labels; jumps[s.ExitLabel] = "break " + end; Type(s.Value.Type, s); var arms = new StringBuilder(); bool rest = false;
				foreach (var k in s.Cases.OrderBy(k => k.Clauses.Any(x => x is IDefaultCaseClauseOperation)))
				{
					bool none = k.Clauses.Any(x => x is IDefaultCaseClauseOperation); rest |= none;
					arms.Append(none ? "_" : string.Join(" | ", k.Clauses.Select(x => x is ISingleValueCaseClauseOperation { Value.ConstantValue: { HasValue: true, Value: not (null or string or float or double) } } one ? Literal(one.Value.ConstantValue.Value, one.Value.Type, x).Trim('(', ')') : throw new Unknown(x, "this case")))).Append(" => {\n").Append(string.Concat(k.Body.Select(S))).Append("}\n");
				}
				return $"{end}: {{ match {E(s.Value)} {{\n{arms}{(rest ? "" : "_ => {}\n")}}} }}\n";
		}
		throw new Unknown(o, "this kind of code (" + o.Kind + ")");
	}
	/// A block with `goto` in it: its parts between the labels stand in a loop, and a jump says which part comes next.
	readonly HashSet<ILocalSymbol> raised = new(SymbolEqualityComparer.Default);
	string Jumping(IBlockOperation b)
	{
		int n = ++labels; string at = "part_" + n, loop = "'g" + n; var parts = new List<List<IOperation>> { new() }; foreach (var o in b.Operations) { if (o is ILabeledOperation l) { jumps[l.Label] = $"{{ {at} = {parts.Count}; continue {loop}; }}"; parts.Add(new()); } parts[^1].Add(o); }
		var all = new StringBuilder(); foreach (var d in b.Operations.Select(o => o is ILabeledOperation l ? l.Operation : o).OfType<IVariableDeclarationGroupOperation>().SelectMany(g => g.Declarations).SelectMany(d => d.Declarators)) if (!d.Symbol.IsRef && !Nothing(d.Symbol.Type)) { string type = Type(d.Symbol.Type, d); all.Append($"let mut {Id(d.Symbol.Name)}: {type} = {(Thing(d.Symbol.Type) != null ? type + "(0)" : "Default::default()")};\n"); raised.Add(d.Symbol); }
		return "{\n" + all + $"let mut {at} = 0;\n#[allow(unreachable_code)]\n{loop}: loop {{\n" + string.Concat(parts.Select((p, i) => $"if {at} == {i} {{\n{string.Concat(p.Select(S))}{at} = {i + 1};\n}}\n")) + $"break {loop};\n}}\n}}\n";
	}
	string Block(IOperation o) => o is IBlockOperation ? S(o).TrimEnd() : "{\n" + S(o) + "}";
	string Label(ILoopOperation l) { string n = "'l" + ++labels; jumps[l.ExitLabel] = "break " + n; jumps[l.ContinueLabel] = "continue " + n; return n; }
	/// C#'s `continue` does what stands at the loop's end; Rust's does not.
	string Loop(ILoopOperation l, IOperation test, bool first, string end)
	{
		string n = Label(l), flag = "again_" + n[2..], check = test == null ? "" : $"if !({E(test)}) {{ break {n}; }}\n";
		return $"let mut {flag} = false;\n{n}: loop {{\nif {flag} {{\n{end}{(first ? "" : check)}}}\n{flag} = true;\n{(first ? check : "")}{S(l.Body)}}}\n";
	}
	string Do(IOperation o)
	{
		switch (Bare(o))
		{
			case ISimpleAssignmentOperation a:
				if (Bare(a.Target) is IDiscardOperation) return "let _ = " + E(a.Value) + ";\n"; var last = Bare(a.Value) as ISimpleAssignmentOperation;
				// a = b = 5: the last one first, then what is in it.
				if (last != null && (SymbolEqualityComparer.Default.Equals(a.Value.Type, last.Type) || !Simple(last.Target))) { string first = Do(last); return first + Set(P(a.Target), E(last.Target), a.Target, last.Target.Type); }
				return Set(P(a.Target), E(a.Value), a.Target, a.Value.Type);
			case ICoalesceAssignmentOperation c: { var pc = P(c.Target); return $"{{ {pc.Pre} if ({pc.Get}).is_null() {{ {pc.Set(E(c.Value))} }} }}\n"; }
			case IConditionalAccessOperation or IAwaitOperation or IDeconstructionAssignmentOperation: return E(Bare(o)) + ";\n";
			case ICompoundAssignmentOperation c:
				if (c.Target.Type.SpecialType == SpecialType.System_String) { var ps = P(c.Target); return $"{{ {ps.Pre} {ps.Set($"cat(&[&({ps.Get}), &({E(Unboxed(c.Value))})])")} }}\n"; } var p = P(c.Target); var t = c.Target.Type; string left = p.Get; bool stat = t.Name is "StatModifier" or "DefenseStat"; ITypeSymbol sum = c.OperatorMethod != null || stat ? t : c.OperatorKind is BinaryOperatorKind.LeftShift or BinaryOperatorKind.RightShift ? t : c.Value.Type;
				if (!stat && Thing(t) == null && c.OperatorMethod == null && Type(sum, c) != Type(t, c)) left = $"({left} as {Type(sum, c)})"; string v = Two(c.OperatorKind, left, "n_", c.OperatorMethod != null ? t : sum, c); if (!stat && c.OperatorMethod == null && Type(sum, c) != Type(t, c)) v = $"({v} as {Type(t, c)})";
				return $"{{ {p.Pre} let n_ = {E(c.Value)}; {p.Set(v)} }}\n";
			case IIncrementOrDecrementOperation i:
				var q = P(i.Target); string one = Float(i.Type) ? "1.0" : "1"; return $"{{ {q.Pre} {q.Set($"({q.Get} {(i.Kind == OperationKind.Increment ? "+" : "-")} {one})")} }}\n";
			case IInvocationOperation { TargetMethod: { Name: "Normalize", ContainingType.Name: "Vector2" }, Instance: { } on } n: var w = P(on); return $"{{ {w.Pre} {w.Set($"({w.Get}).normal()")} }}\n";
			case IInvocationOperation i:
				// What the class it comes from does, which in tModLoader is nothing.
				if (i.Instance?.Syntax is BaseExpressionSyntax && i.TargetMethod.DeclaringSyntaxReferences.Length == 0 && Kind(i.TargetMethod.ContainingType) != null) return ""; return Call(i) + ";\n";
		}
		throw new Unknown(o, "this kind of code (" + o.Kind + ")");
	}
	string Set(Place p, string v, IOperation target, ITypeSymbol from) => p.Pre == "" ? p.Set(v) + "\n" : $"{{ {p.Pre} let n_ = {v}; {p.Set("n_")} }}\n";

	// ---- Methods

	/// What the Rust compiler did not take last time, with its reason.
	public readonly Dictionary<string, string> Refused = new();
	readonly HashSet<string> madeNames = new();
	/// The class the method at hand is written for: one that inherits it and puts something of its own in the place of what it calls has a method of its own.
	INamedTypeSymbol self; INamedTypeSymbol Who => self ?? inside.ContainingType;
	static bool OnThis(IOperation instance) => instance != null && Bare(instance) is IInstanceReferenceOperation;
	static IPropertySymbol Prop(INamedTypeSymbol t, string name) { for (; t != null && t.DeclaringSyntaxReferences.Length > 0; t = t.BaseType) if (t.GetMembers(name).OfType<IPropertySymbol>().FirstOrDefault() is { } p) return p; return null; }
	/// The variable or property that is meant: of a property others may replace, that of the class at hand.
	ISymbol Real(IMemberReferenceOperation r) => r.Member is IPropertySymbol { IsStatic: false } p && (p.IsVirtual || p.IsAbstract || p.IsOverride) && p.DeclaringSyntaxReferences.Length > 0 && Family(p.ContainingType) == null && OnThis(r.Instance) && Bare(r.Instance).Syntax is not BaseExpressionSyntax && (self ?? inside?.ContainingType) is { } who ? Prop(who, p.Name) ?? p : r.Member;
	readonly Dictionary<(IMethodSymbol M, INamedTypeSymbol As), bool> differs = new(new ByBoth());
	bool Differs(IMethodSymbol m, INamedTypeSymbol t)
	{
		if (differs.TryGetValue((m, t), out bool known)) return known; var seen = new HashSet<IMethodSymbol>(SymbolEqualityComparer.Default); var from = m.ContainingType; bool Same(ISymbol a, ISymbol b) => SymbolEqualityComparer.Default.Equals(a, b);
		bool Go(IMethodSymbol x)
		{
			if (x == null || !seen.Add(x) || x.DeclaringSyntaxReferences.Length == 0 || Body(x) is not { } body) return false;
			foreach (var o in body.DescendantsAndSelf())
				if (o is IPropertyReferenceOperation p && OnThis(p.Instance))
				{
					if (p.Property.DeclaringSyntaxReferences.Length == 0) { if (p.Property.Name is "Type" or "Texture" || Prop(t, p.Property.Name) != null) return true; continue; }
					bool free = (p.Property.IsVirtual || p.Property.IsAbstract || p.Property.IsOverride) && Bare(p.Instance).Syntax is not BaseExpressionSyntax; var its = free ? Prop(t, p.Property.Name) : p.Property; if (free && !Same(its, Prop(from, p.Property.Name))) return true; if (its != null && !Auto(its) && Go(its.GetMethod)) return true;
				}
				else if (o is IInvocationOperation i && OnThis(i.Instance))
				{
					var c = i.TargetMethod; bool free = (c.IsVirtual || c.IsAbstract || c.IsOverride) && Bare(i.Instance).Syntax is not BaseExpressionSyntax; bool Fits1(IMethodSymbol q) => q.Parameters.Length == c.Parameters.Length;
					var its = free ? Own(t, c.Name, Fits1) : c; if (free && !Same(its, Own(from, c.Name, Fits1))) return true; if (Go(its)) return true;
				}
			return false;
		}
		return differs[(m, t)] = Go(m);
	}
	/// Whether its FindFrame sets `NPC.frame.Width` (or `X`), or the whole of `NPC.frame`.
	bool Sets(INamedTypeSymbol t, string part, bool whole) => Own(t, "FindFrame") is { } m && Body(m) is { } b && b.DescendantsAndSelf().OfType<IAssignmentOperation>().Any(a => Bare(a.Target) is IMemberReferenceOperation r && (whole && r.Member.Name == "frame" || r.Member.Name == part && Bare(r.Instance ?? r) is IMemberReferenceOperation { Member.Name: "frame" }));
	HashSet<IMethodSymbol> taken; readonly List<IMethodSymbol> unplaced = new();
	/// Whether it runs because something else of the mod calls it.
	bool Taken(IMethodSymbol m) { if (taken == null) { taken = new(SymbolEqualityComparer.Default); foreach (var (k, d) in made) if (Good(d)) taken.Add(k.Item1); } return taken.Contains(m); }
	Made Translate(IMethodSymbol m, INamedTypeSymbol t = null)
	{
		var its = m.ContainingType; if (t != null && !m.IsStatic && m.MethodKind != MethodKind.Constructor && !SymbolEqualityComparer.Default.Equals(t, its) && Derives(t, its) && Differs(m, t)) its = t;
		if (made.TryGetValue((m, its), out var d)) return d; var (self0, concrete0, leave0) = (self, concrete, leave); self = concrete = its; leave = null;
		try { return Written(m, its); } finally { (self, concrete, leave) = (self0, concrete0, leave0); }
	}
	Made Written(IMethodSymbol m, INamedTypeSymbol its)
	{
		Made d;
		d = made[(m, its)] = new Made { Name = Snake(its.Name) + "_" + Snake(m.Name.Replace("get_", "").Replace(".cctor", "begin").Replace(".ctor", "new")) }; for (int i = 2; !madeNames.Add(d.Name); i++) d.Name = d.Name.TrimEnd("0123456789".ToCharArray()) + i;
		var (was, at, meant0) = (now, inside, meant); (now, inside) = (d, m); if (m.IsGenericMethod) { if (m.TypeArguments.Any(t => t.TypeKind == TypeKind.TypeParameter)) { d.Error = "a method with types as its arguments"; (now, inside) = (was, at); return d; } meant = new(SymbolEqualityComparer.Default); for (int i = 0; i < m.TypeParameters.Length; i++) meant[m.OriginalDefinition.TypeParameters[i]] = m.TypeArguments[i]; }
		try
		{
			if (Refused.TryGetValue(d.Name, out string why)) throw new Unknown(null, "its Rust does not hold: " + why); if (m.MethodKind == MethodKind.Constructor) { d.Text = Constructor(m, d.Name); return d; } var b = Body(m); if (b == null) throw new Unknown(null, "it has no code here"); var ps = m.Parameters.Where(p => !Nothing(p.Type)).ToList(); bool spawn = m.Name == "SpawnChance";
			string head = string.Join(", ", (Me(m) is { } me && !spawn ? new[] { "mut me: " + me } : Array.Empty<string>()).Concat(spawn ? new[] { "player_: Player, x_: i32, y_: i32" } : ps.Select(p => ByValue(p) ? $"mut {(p.Name == "_" ? "none_" : Id(p.Name))}: {Type(p.Type, b)}" : $"{Id(p.Name)}: &mut {Type(p.Type, b)}")));
			string text, back = Back(m, b); var needs = new HashSet<Made>(d.Needs); bool loose0 = loose; loose = false;
			try { text = Block(b); }
			// A long method of a thing would be lost for one line of it: once more, and now a statement can be left out wherever it stands.
			catch (Unknown) when (Kind(its) is "ModNPC" or "ModProjectile" && (m.ReturnsVoid || m.Name is "PreAI" or "PreDraw") || Kind(its) is "GlobalNPC" or "GlobalProjectile" && m.Name is "PreAI" or "PreDraw" || (Sole(its) || Family(its) != null) && m.ReturnsVoid || Family(its) != null && m.Name == "AI") { loose = d.Cut = true; d.Needs = needs; foreach (var v in b.DescendantsAndSelf().OfType<IVariableDeclaratorOperation>()) { gone.Remove(v.Symbol); bare.Remove(v.Symbol); } text = Block(b); }
			finally { loose = loose0; }
			// `yield return`: all of them at once, in a list.
			if (b.Descendants().Any(o => o.Kind is OperationKind.YieldReturn or OperationKind.YieldBreak)) { if (!back.StartsWith("List<") || !text.StartsWith("{")) throw new Unknown(b, "yield return in " + back); text = $"{{\nlet yield_ = {back.Replace("List<", "List::<")}::new();\n{text[1..^1]}return yield_;\n}}"; } else
			if (back != "()" && !m.ReturnsVoid && b is IBlockOperation k && (k.Operations.LastOrDefault() is not IReturnOperation || k.Operations.Any(o => o is ILabeledOperation))) text = text[..^1] + "#[allow(unreachable_code)]\n{ unreachable!() }\n}";
			d.Text = $"fn {d.Name}({head}){(back == "()" ? "" : " -> " + back)} {Once(text)}\n";
		}
		catch (Exception e) when (e is not OutOfMemoryException) { d.Error = e is Unknown ? e.Message : "the translator does not understand it: " + e.Message; if (e is not Unknown && Environment.GetEnvironmentVariable("TRS_WHY") != null) Console.Error.WriteLine(e); }
		finally { (now, inside) = (was, at); meant = meant0; }
		return d;
	}
	readonly string[] regens = { "", "", "" };
	/// What fills the variables of a class before anything runs: `static X()`, and what the `SetStaticDefaults` of a thing puts into a variable of the mod.
	void Filled()
	{
		var done = new HashSet<ISymbol>(SymbolEqualityComparer.Default); var first = new List<string>();
		void Begins()
		{
			while (fields.Keys.Where(f => f.IsStatic).Select(f => f.ContainingType).Where(c => done.Add(c)).ToList() is { Count: > 0 } more)
				foreach (var c in more)
					if (c.StaticConstructors.FirstOrDefault(x => x.DeclaringSyntaxReferences.Length > 0) is { } begin) { var d = Translate(begin); if (Good(d)) first.Add(d.Name + "();"); else Report.Miss(Where(begin), d.Error ?? "it needs something that could not be translated"); }
		}
		Begins();
		foreach (var t in things.Where(t => Things5.Contains(Kind(t)) && (JustThese == null || JustThese.Contains(t.Name))))
		{
			if (Own(t, "SetStaticDefaults") is not { } set || Body(set) is not { } body) continue;
			static ISymbol Into(IOperation o) => Bare(o) switch { IArrayElementReferenceOperation a => Into(a.ArrayReference), IPropertyReferenceOperation { Property.IsIndexer: true, Instance: { } i } => Into(i), IMemberReferenceOperation m => m.Member, _ => null };
			var some = Statements(body).Where(s => s is IExpressionStatementOperation { Operation: ISimpleAssignmentOperation { Target: var into } } && Into(into) is { IsStatic: true } v && fields.ContainsKey(v)).ToList();
			if (some.Count > 0 && Written(set, t, some, "static_", "") is { } n) awakes.Add(n + "();");
		}
		Begins(); awakes.InsertRange(0, first);
	}
	/// The rest of its `SetDefaults` as a method; null: nothing of it can be written.
	string Born(INamedTypeSymbol t) => Own(t, "SetDefaults") is { } m && rest.TryGetValue(t, out var all) && all.Count > 0 ? Written(m, t, all, "born_", Kind(t) == "ModNPC" ? "mut me: Npc" : "mut me: Projectile") : null;
	/// Some of the statements of a method as one of its own.
	string Written(IMethodSymbol m, INamedTypeSymbol t, List<IOperation> all, string before, string head)
	{
		 if (made.TryGetValue((m, t), out var d)) return d.Error == null ? d.Name : null;
		var (self0, concrete0) = (self, concrete); self = concrete = t; d = made[(m, t)] = new Made { Name = before + Snake(t.Name) }; for (int i = 2; !madeNames.Add(d.Name); i++) d.Name = before + Snake(t.Name) + i; string refused = Refused.GetValueOrDefault(d.Name);
		var (was, at, meant0) = (now, inside, meant); (now, inside) = (d, m); meant = new(SymbolEqualityComparer.Default); var text = new System.Text.StringBuilder();
		try
		{
			foreach (var s in all)
			{
				var needs = new HashSet<Made>(d.Needs); var mine = s.DescendantsAndSelf().OfType<IVariableDeclaratorOperation>().Select(v => v.Symbol).ToHashSet<ISymbol>(SymbolEqualityComparer.Default);
				try { if (refused != null) throw new Unknown(s, "its Rust does not hold: " + refused); if (s is IVariableDeclarationGroupOperation || s.DescendantsAndSelf().OfType<ILocalReferenceOperation>().Any(l => !mine.Contains(l.Local))) throw new Unknown(s, "a value of a variable"); string one = S(s); if (d.Needs.Any(n => !Good(n))) throw new Unknown(s, "it needs what is left out"); text.Append(one); }
				catch (Exception e) when (e is not OutOfMemoryException) { d.Needs = needs; Report.Miss(Where(m), "not a fixed value: " + Short(s.Syntax)); }
			}
		}
		finally { (now, inside) = (was, at); meant = meant0; (self, concrete) = (self0, concrete0); }
		if (text.Length == 0) { d.Error = "nothing of it is known"; return null; } if (head == "" && System.Text.RegularExpressions.Regex.IsMatch(text.ToString(), @"\bme\b") && Me(m) is { } nobody) text.Insert(0, $"let me: {nobody} = Nul::null();\n"); d.Text = $"fn {d.Name}({head}) {{\n{text}}}\n"; return d.Name;
	}
	/// A function that only reads and asks one tile the same thing over and over (Calamity's search for a place: 20,000 places of 15,000 tiles) asks once: each
	/// question goes to the game.
	static string Once(string text)
	{
		foreach (System.Text.RegularExpressions.Match m in System.Text.RegularExpressions.Regex.Matches(text, @"let mut (\w+): Tile = [^\n]*;\n"))
		{
			string name = m.Groups[1].Value; if (System.Text.RegularExpressions.Regex.Matches(text, $@"\b{name}(\)|\.\d)? = ").Count > 0 || System.Text.RegularExpressions.Regex.Matches(text, $@"let mut {name}\b").Count != 1) continue;
			if (System.Text.RegularExpressions.Regex.Matches(text, @"\b(\w+)\(").Any(c => !Reads.Contains(c.Groups[1].Value) && !c.Groups[1].Value.EndsWith("_tile_retrieval"))) return text;
			foreach (string what in new[] { "KIND", "WALL" }) { string ask = $"{{ let e_ = {name}; (e_.whole(tile::{what}) as u16) }}"; if (text.Split(ask).Length < 4) continue; string kept = $"{name}_{what.ToLowerInvariant()}_"; text = text.Replace(ask, kept); int at = text.IndexOf(m.Value) + m.Length; text = text.Insert(at, $"let {kept} = {ask};\n"); }
		}
		return text;
	}
	static readonly HashSet<string> Reads = new() { "at", "whole", "is", "get", "in_world", "of_world", "exact_of_world", "is_null", "is_so", "Pt", "default", "if", "return" };
	static bool Good(Made m) { var seen = new HashSet<Made>(); bool Go(Made x) => !seen.Add(x) || x.Error == null && x.Needs.All(Go); return Go(m); }

	/// What the port calls, by the methods of tModLoader. Empty: nothing in the mod has code that could be taken.
	const string HELD = "with_item(Player(p).held()); ", START = "@fresh(p)@ ";
	public string Code()
	{
		// The program has the rest (`BothCode`).
		var theirs = things.ToList(); if (RunsBoth) things.RemoveAll(t => !InPieces(t)); try { return Pieces(); } finally { things.Clear(); things.AddRange(theirs); }
	}
	/// For whoever works on the translator: `TMOD_ONLY=Class,Other` translates what these do and nothing else, in seconds.
	static readonly HashSet<string> JustThese = Environment.GetEnvironmentVariable("TMOD_ONLY")?.Split(',').ToHashSet();
	string Pieces()
	{
		var output = new StringBuilder(); var used = new HashSet<string>(); var reset = new List<string>(); var ticks = new List<string>(); bool counts = false;
		string Hook(INamedTypeSymbol t, string name, Func<IMethodSymbol, bool> which = null)
		{
			if (JustThese != null && !JustThese.Contains(t.Name)) return null; if (Own(t, name, which) is not { IsOverride: true } m || inFile.Contains(m) || RunsBoth && Kind(t) == "ModSystem" && name != "ModifyWorldGenTasks") return null; used.Add(t.Name + "." + name); var d = Translate(m, t); if (Good(d)) { Report.Did("methods with code"); return d.Name; }
			Report.Miss(Where(m), d.Error ?? "it needs something that could not be translated"); return null;
		}
		void Out(string sign, string body) => output.Append("#[no_mangle]\npub extern \"C\" fn ").Append(sign).Append(" {\n").Append(body).Append("\n}\n");
		Blows(Hook, reset); Shows(Hook); More(Hook, Out, reset, ticks, used, ref counts, output);
		int at = 0;
		foreach (var t in things.Where(t => Things5.Contains(Kind(t))))
		{
			Program.Part(0.65 + 0.25 * at++ / things.Count, $"translating what it does: {t.Name} ({at} of {things.Count})");
			if (Gone.Contains(Kind(t)[3..].ToLowerInvariant() + ":" + Names[t])) continue;
			string n = Names[t], C1 = Snake(t.Name).ToUpperInvariant();
			switch (Kind(t))
			{
				case "ModItem":
					if (Hook(t, "UpdateInventory") is { } carry) ticks.Add($"(|p: Player| {{ let kind = {Number("ITEM", Name + ":" + n)}; for i in 0..=58 {{ if Item::of(p, i).kind() == kind {{ with_item(Item::of(p, i)); {carry}(p); }} }} }})");
					if (Hook(t, "CanUseItem") is { } can) Out($"item_{n}_can_use(p: i32) -> i32", HELD + $"{can}(Player(p)) as i32"); if (Hook(t, "UseItem") is { } use) Out($"item_{n}_use(p: i32)", HELD + $"used(Player(p), {use}(Player(p)));"); if (Hook(t, "HoldItem") is { } hold) Out($"item_{n}_hold(p: i32)", HELD + $"{hold}(Player(p));");
					if (Hook(t, "AltFunctionUse") is { } alt) Out($"item_{n}_alt_use(p: i32) -> i32", HELD + $"{alt}(Player(p)) as i32"); if (sets.Contains(n) && Hook(t, "UpdateArmorSet") is { } whole) Out($"set_{n}_equip(p: i32)", START + $"with_item(Item::of(Player(p), 60)); {whole}(Player(p));");
					string aimed = Hook(t, "ModifyShootStats"); if (aimed != null)
						{
							string own = Hook(t, "Shoot"); Out($"item_{n}_shoot(p: i32, x: f32, y: f32, sx: f32, sy: f32, kind: i32, damage: i32, knock_back: f32) -> i32", HELD + $"let (mut at, mut by, mut kind, mut damage, mut knock_back) = (V2(x, y), V2(sx, sy), kind, damage, knock_back);\n{aimed}(Player(p), &mut at, &mut by, &mut kind, &mut damage, &mut knock_back);\nif {(own == null ? "true" : own + "(Player(p), at, by, kind, damage, knock_back)")} {{ Projectile::new(p, (at.0, at.1), (by.0, by.1), kind, damage, knock_back, [0.0, 0.0]); }}\n0");
						}
						else if (Hook(t, "Shoot") is { } shoot) Out($"item_{n}_shoot(p: i32, x: f32, y: f32, sx: f32, sy: f32, kind: i32, damage: i32, knock_back: f32) -> i32", HELD + $"{shoot}(Player(p), V2(x, y), V2(sx, sy), kind, damage, knock_back) as i32");
					if (Hook(t, "OnHitNPC") is { } hit) Out($"item_{n}_hit_npc(p: i32, n: i32, damage: i32, knock_back: f32, crit: i32)", HELD + $"{hit}(Player(p), Npc(n), Hit {{ damage, knock_back, crit: crit != 0, direction: Player(p).whole(player::DIRECTION), pvp: false, ..Default::default() }}, damage);");
					{ string asks = Hook(t, "ConsumeItem"), then = Hook(t, "OnConsumeItem"); if (asks != null || then != null) Out($"item_{n}_uses_up(p: i32, at: i32) -> i32", "with_item(if at < 0 { Player(p).held() } else { Item::of(Player(p), at) }); " + (asks == null ? "" : $"if !{asks}(Player(p)) {{ return 0; }} ") + (then == null ? "" : $"{then}(Player(p)); ") + "1"); }
					if (Hook(t, "CanConsumeAmmo") is { } cc) Out($"item_{n}_uses_ammo(p: i32) -> i32", HELD + $"{cc}(Item(-1), Player(p)) as i32"); if (Hook(t, "UseSpeedMultiplier") is { } us) Out($"item_{n}_use_speed(p: i32) -> f32", HELD + $"{us}(Player(p))");
					string lies = Hook(t, "UseStyle"), rests = Hook(t, "HoldStyle"), size = PicOf(t) is var pic0 ? $"Rect(0, 0, {pic0}.1, {pic0}.2)" : null; if (lies != null || rests != null) Out($"item_{n}_style(p: i32, hold: i32)", HELD + (lies == null ? "" : $"if hold == 0 {{ {lies}(Player(p), {size}); }} ") + (rests == null ? "" : $"if hold != 0 {{ {rests}(Player(p), {size}); }}"));
					if (Hook(t, "MeleeEffects") is { } me1) Out($"item_{n}_blade(p: i32, x: i32, y: i32, width: i32, height: i32)", HELD + $"{me1}(Player(p), Rect(x, y, width, height));");
					if (Hook(t, "CanRightClick") is { } cr) { const string THAT = "with_item(Item::of(Player(p), at)); "; Out($"item_{n}_can_open(p: i32, at: i32) -> i32", THAT + $"{cr}() as i32"); string opens = Hook(t, "RightClick"), uses = Hook(t, "ConsumeItem"); Out($"item_{n}_open(p: i32, at: i32) -> i32", THAT + (opens == null ? "" : $"{opens}(Player(p)); ") + (uses == null ? "1" : $"{uses}(Player(p)) as i32")); }
					string a = Hook(t, "UpdateAccessory"), e = Hook(t, "UpdateEquip"); if (a != null || e != null) Out($"item_{n}_equip(p: i32)", START + $"with_worn(p, {Number("ITEM", Name + ":" + n)}); " + (e != null ? e + "(Player(p));" : "") + (a != null ? a + "(Player(p), false);" : "")); break;
				case "ModProjectile" or "ModNPC":
				{
					bool shot = Kind(t) == "ModProjectile"; string w = shot ? "Projectile" : "Npc", h = (shot ? "projectile_" : "npc_") + n; string birth = births.GetValueOrDefault(t); if (Born(t) is { } first) { birth += $"{first}({w}(p)); "; } string pre = Hook(t, "PreAI"), ai = Hook(t, "AI"), post = Hook(t, "PostAI"); bool own = Moves.Contains(t);
					string begin = "";
					bool kept = Keeps(t); if (kept || birth != null) { counts = true; statics["SEEN_" + C1] = $"static SEEN_{C1}: Seen<{(shot ? 1001 : 201)}> = Seen::new();"; begin = $"if SEEN_{C1}.is_new(p) {{ {Firsts(t)}{birth}}}\n"; }
					if (pre != null || begin != "") Out($"{h}_pre_ai(p: i32) -> i32", begin + (pre != null ? $"{pre}({w}(p)) as i32" : "1")); if (own) Out($"{h}_ai(p: i32)", ai != null ? $"{ai}({w}(p));" : ""); else if (ai != null) post = post == null ? ai : $"{{ {ai}({w}(p)); }} {post}"; if (post != null) Out($"{h}_post_ai(p: i32)", $"{post}({w}(p));");
					if (Hook(t, "OnSpawn") is { } born) { if (begin == "") { counts = true; statics["SEEN_" + C1] = $"static SEEN_{C1}: Seen<{(shot ? 1001 : 201)}> = Seen::new();"; } string all0 = $"if SEEN_{C1}.is_new(p) {{ {Firsts(t)}{birth}{born}({w}(p)); }}\n"; output.Replace($"fn {h}_pre_ai(p: i32) -> i32 {{\n{begin}", $"fn {h}_pre_ai(p: i32) -> i32 {{\n{all0}"); if (begin == "" && pre == null) Out($"{h}_pre_ai(p: i32) -> i32", all0 + "1"); begin = all0; }
					starting[t] = begin; string gone = begin != "" ? $"SEEN_{C1}.gone(p);\n" : "";
					if (shot)
					{
						string kill = Hook(t, "OnKill") ?? Hook(t, "Kill"); Out($"{h}_kill(p: i32) -> i32", (kill != null ? $"{kill}(Projectile(p), Projectile(p).whole(projectile::TIME_LEFT));\n" : "") + gone + "0"); if (Hook(t, "OnTileCollide") is { } wall) Out($"{h}_collide(p: i32, x: f32, y: f32) -> i32", $"{wall}(Projectile(p), V2(x, y)) as i32");
						if (Hook(t, "ShouldUpdatePosition") is { } su) Out($"{h}_moves(p: i32) -> i32", $"{su}(Projectile(p)) as i32"); if (Hook(t, "MinionContactDamage") is { } mc) Out($"{h}_contact(p: i32) -> i32", $"{mc}(Projectile(p)) as i32"); if (Hook(t, "CanDamage") is { } cd) Out($"{h}_can_damage(p: i32) -> i32", $"{cd}(Projectile(p)).unwrap_or(true) as i32"); if (Hook(t, "CanHitNPC") is { } cn) Out($"{h}_can_hit_npc(p: i32, n: i32) -> i32", $"{cn}(Projectile(p), Npc(n)).unwrap_or(true) as i32"); if (Hook(t, "CanHitPlayer") is { } cp) Out($"{h}_can_hit_player(p: i32, who: i32) -> i32", $"{cp}(Projectile(p), Player(who)) as i32");
						if (Hook(t, "Colliding") is { } mt) Out($"{h}_meets(p: i32, x: i32, y: i32, width: i32, height: i32, to_x: i32, to_y: i32, to_width: i32, to_height: i32) -> i32", $"{mt}(Projectile(p), Rect(x, y, width, height), Rect(to_x, to_y, to_width, to_height)).map_or(-1, |v| v as i32)");
						if (Hook(t, "ModifyHitNPC") is { } mh) Out($"{h}_damages(p: i32, n: i32, damage: i32, knock_back: f32, direction: i32, crit: i32) -> i32", $"let mut c = Change::new(knock_back, direction, crit != 0); {mh}(Projectile(p), Npc(n), &mut c); c.keep(); damage");
						if (Hook(t, "OnHitNPC") is { } hn) Out($"{h}_hit_npc(p: i32, n: i32, damage: i32, knock_back: f32, crit: i32)", $"{hn}(Projectile(p), Npc(n), Hit {{ damage, knock_back, crit: crit != 0, direction: Projectile(p).whole(projectile::DIRECTION), pvp: false, ..Default::default() }}, damage);"); if (Hook(t, "OnHitPlayer") is { } hp) Out($"{h}_hit_player(p: i32, who: i32)", $"{hp}(Projectile(p), Player(who), Hit {{ damage: Projectile(p).whole(projectile::DAMAGE), pvp: !Projectile(p).is(projectile::HOSTILE) && Projectile(p).whole(projectile::OWNER) != who, ..Default::default() }});");
					}
					else
					{
						string kill = Hook(t, "OnKill"); if (kill != null || gone != "") Out($"{h}_kill(p: i32) -> i32", (kill != null ? kill + "(Npc(p));\n" : "") + gone + "1"); if (Hook(t, "HitEffect") is { } he) Out($"{h}_hit(p: i32, direction: i32, damage: i32)", $"{he}(Npc(p), Hit {{ damage, direction, ..Default::default() }});"); if (Hook(t, "OnHitPlayer") is { } hp) Out($"{h}_hit_player(p: i32, who: i32)", $"{hp}(Npc(p), Player(who), Hit {{ damage: Npc(p).whole(npc::DAMAGE), ..Default::default() }});");
						// It counts in pictures here, so one is one high.
						if (Hook(t, "FindFrame") is { } ff) { bool wide = Sets(t, "Width", true), columns = wide || Sets(t, "X", false); Out($"{h}_frame(p: i32)", (columns ? "before_columns(Npc(p));\n" : "") + $"{ff}(Npc(p), 1);\nin_pictures(Npc(p));" + (columns ? $"\nin_columns(Npc(p), {(wide ? "true" : "false")});" : "") + (columned.TryGetValue(t, out var by) ? $"\nby_column(Npc(p), {by.wide}, {by.high});" : "")); Untimed(n); }
						if (Hook(t, "UpdateLifeRegen") is { } lr) Out($"{h}_regen(p: i32, damage: i32) -> i32", $"let mut damage = damage;\n{lr}(Npc(p), &mut damage);\ndamage");
						if (Hook(t, "ApplyDifficultyAndPlayerScaling") is { } sc) Out($"{h}_scaled(p: i32, players: i32, balance: f32, boost: f32)", $"{sc}(Npc(p), players, balance, boost);"); LandCode(t, name => Hook(t, name), Out, START); if (Hook(t, "CheckActive") is { } ca) Out($"{h}_may_leave(p: i32) -> i32", $"{ca}(Npc(p)) as i32"); if (Hook(t, "CheckDead") is { } dd) Out($"{h}_may_die(p: i32) -> i32", $"{dd}(Npc(p)) as i32"); if (Hook(t, "CanHitPlayer", m => m.Parameters.Length == 2) is { } ch) Out($"{h}_can_hit_player(p: i32, who: i32) -> i32", $"{ch}(Npc(p), Player(who), &mut 0) as i32"); if (Hook(t, "SpawnChance") is { } sp) Out($"{h}_spawn_chance(p: i32, x: i32, y: i32) -> f32", $"let w = {sp}(Player(p), x, y).max(0.0);\nw / (1.0 + w)");
					}
					break;
				}
				case "ModBiome" or "ModMount" or "ModPrefix": LandCode(t, name => Hook(t, name), Out, START); break;
				case "ModBuff":
					foreach (var (who, w) in new[] { ("Player", "player"), ("NPC", "npc") })
						if (Own(t, "Update", m => m.Parameters.Length == 2 && m.Parameters[0].Type.Name == who) is { } m) { used.Add(t.Name + ".Update"); var d = Translate(m, t); if (Good(d)) { Report.Did("methods with code"); Out($"buff_{n}_{w}(who: i32, slot: i32)", (who == "Player" ? START.Replace("(p)", "(who)") : "") + $"{d.Name}({(who == "NPC" ? "Npc" : who)}(who), &mut {{ slot }});"); } else Report.Miss(Where(m), d.Error ?? "it needs something that could not be translated"); } break;
				case "ModPlayer":
					if (Hook(t, "ResetEffects") is { } re) reset.Add(re); if (Hook(t, "PreUpdate") is { } pu) starts.Add($"{pu}(Player(p));"); if (Hook(t, "ProcessTriggers") is { } pt) starts.Add($"if p == tmod_rt::me() && !Player(p).is(player::DEAD) {{ {pt}(Player(p), The); }}"); if (Hook(t, "UpdateDead") is { } ud) starts.Add($"if Player(p).is(player::DEAD) {{ {ud}(Player(p)); }}"); if (Hook(t, "OnEnterWorld") is { } ew) enters.Add($"{ew}(Player(p));");
					if (Hook(t, "UpdateBadLifeRegen") is { } bad) regens[0] += $"{bad}(Player(p));\n"; if (Hook(t, "UpdateLifeRegen") is { } well) regens[1] += $"{well}(Player(p));\n"; if (Hook(t, "NaturalLifeRegen") is { } slow) regens[2] += $"{slow}(Player(p), &mut regen);\n";
					foreach (string h in new[] { "PreUpdateBuffs", "PostUpdateBuffs", "UpdateEquips", "PostUpdateEquips", "PostUpdateMiscEffects", "PreUpdateMovement", "PostUpdate" }) if (Hook(t, h) is { } y) ticks.Add(y); break;
			}
			// What else it does that nothing here has taken.
			foreach (var m in t.GetMembers().OfType<IMethodSymbol>().Where(m => m.IsOverride && m.MethodKind == MethodKind.Ordinary && !used.Contains(t.Name + "." + m.Name) && !inFile.Contains(m) && m.Name is not ("SetDefaults" or "SetStaticDefaults" or "AddRecipes" or "AddRecipeGroups" or "ModifyNPCLoot" or "FindFrame"))) unplaced.Add(m);
		}
		// ResetEffects comes before the first of a tick that asks for it: what is worn, a buff, or the tick itself.
		if (reset.Count > 0) { statics["DUE"] = "static DUE: Kept<256> = Kept::new();"; output.Append($"fn fresh(p: i32) {{\nif !DUE.get::<bool>(p) {{ DUE.set(p, true); {string.Concat(reset.Select(r => r + "(Player(p)); "))}}}\n}}\n"); }
		output.Replace(START, reset.Count > 0 ? "fresh(p); " : "").Replace(START.Replace("(p)", "(who)"), reset.Count > 0 ? "fresh(who); " : "");
		if (regens[0] != "") Out("player_bad_regen(p: i32)", regens[0]); if (regens[1] != "") Out("player_regen(p: i32)", regens[1]); if (regens[2] != "") Out("player_natural_regen(p: i32, regen: f32) -> f32", "let mut regen = regen;\n" + regens[2] + "regen");
		Sold(Out); Asked(Out); if (around.Any(a => a.Count > 0)) Out("player_around(p: i32)", string.Join("\n", around.SelectMany(a => a)));
		BlowsOut(Out); Bodies(); Filled(); Bodies();
		if (JustThese == null) foreach (var m in unplaced) if (!Taken(m)) Report.Miss(Where(m), "the port has no place where this is called");
		AtTilesLast(Out); Bodies(); Last(Out, counts, reset.Count > 0 || ticks.Count > 0);
		if (ticks.Count > 0 || reset.Count > 0) Out("player_tick(p: i32)", "" + (reset.Count > 0 ? "fresh(p);\n" : "") + string.Concat(ticks.Select(x => x + "(Player(p));\n")) + (reset.Count > 0 ? "DUE.set(p, false);" : ""));
		// A projectile that only must not end as the one it is like has a function too.
		foreach (var t in firsts) output.Replace(Firsts(t), Filled(t)); if (output.Length == 0) return null; var good = choices.Values.ToList().Select(Text).ToList(); good.AddRange(made.Values.Where(Good).Select(d => d.Text)); good.AddRange(helpers.Values.Where(Good).Select(d => d.Text)); good.AddRange(Youngs());
		// A list that only something left out fills: C# would stop at a list that is not there.
		var put = Regex.Matches(string.Join("\n", good) + output, @"\b([A-Z][A-Z0-9_]+)\.with\(\|s_\| s_\.set\(").Select(m => m.Groups[1].Value).ToHashSet();
		foreach (string n in stores.Where(n => !put.Contains(n)).ToList()) if (Regex.Match(statics[n], @"Store<(List|Set|Dict|Queue)<.*> = Store::new\(\|\| Default::default\(\)\)") is { Success: true } l) { statics[n] = statics[n].Replace("Store::new(|| Default::default())", $"Store::new(|| {l.Groups[1].Value}::new())"); if (fields.FirstOrDefault(f => f.Value == n).Key is { } f) Report.Note(Where(f), "what fills this list is left out: it is empty"); } return string.Join("\n", statics.Values) + "\n\n" + string.Concat(owned.Values.Where(o => o.Error == null).Select(o => o.Text)) + string.Join("\n", good) + "\n" + output;
	}
	static bool Derives(INamedTypeSymbol t, INamedTypeSymbol from) { if (from?.TypeKind == TypeKind.Interface && t != null && t.AllInterfaces.Any(i => SymbolEqualityComparer.Default.Equals(i, from))) return true; for (; t != null; t = t.BaseType) if (SymbolEqualityComparer.Default.Equals(t, from)) return true; return false; }
}
