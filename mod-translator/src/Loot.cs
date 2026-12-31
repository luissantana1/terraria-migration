// What falls from creatures and what is in bags: the methods that say it are gone through step by step, as they would run, and the rules they make become rows of
// `drops.toml`. What is not known costs its own row only.
using System; using System.Collections.Generic; using System.Linq; using System.Text; using System.Text.RegularExpressions;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	/// One thing that must be so: a word of `drops.toml`, Rust, or what the mod's code says. `Every`: all of them, for the opposite of several.
	class Term { public string Word, Rust; public IOperation Is; public bool Not; public List<Term> Every; public Term Opposite() => new() { Word = Word, Rust = Rust, Is = Is, Every = Every, Not = !Not }; }
	class Fall
	{
		/// "", "item", "one", "least" or "row" (each only where the one before it has given nothing).
		public string Kind = ""; public List<Term> If = new(); public (long A, long B) Often = (1, 1); public object Item; public long Least = 1, Most = 1; public string CoinsOf; public bool Each, Hidden; public IOperation At;
		public readonly List<Fall> Kids = new(), Else = new(), After = new(), Missed = new();
	}
	/// Something that depends on a condition.
	record Either(List<Term> If, object Yes, object No);
	record Times(long A, long B);
	record Weighed(object Item, long Least, long Most);
	record OneKind(List<object> Ids);
	record Emptied(HashSet<string> Ids);
	class Going { public readonly Dictionary<ISymbol, object> At = new(SymbolEqualityComparer.Default); public readonly List<Term> Way = new(); public object Back; public bool Done; public List<ISymbol> Kind = new(); public object Its; }

	static readonly Dictionary<string, string> Opposites = new() { ["expert"] = "not_expert", ["not_expert"] = "expert", ["hardmode"] = "before_hardmode", ["before_hardmode"] = "hardmode", ["always"] = "", [""] = "always" };
	static string InRust(string word) => word switch { "expert" => Is("EXPERT"), "not_expert" => "!" + Is("EXPERT"), "master" => Is("MASTER"), "hardmode" => Is("HARD_MODE"), "before_hardmode" => "!" + Is("HARD_MODE"), "after_plantera" => Won("PLANT_BOSS"), "" => "false", "always" => "true", _ when word.StartsWith("after:") => $"(marked({Table.Text(word.Split(':')[^1])}) != 0)", _ => throw new Unknown(null, "this condition") };

	/// What a condition comes down to; null: not known.
	List<Term> Terms(IOperation o, Going g, int depth = 0)
	{
		List<Term> One(string word) => new() { new() { Word = word } }; o = Bare(o); if (o == null || depth > 12) return null; if (o.ConstantValue is { HasValue: true, Value: bool so }) return One(so ? "always" : "");
		if (Settled(o) is { } sure) return One(sure ? "always" : "");
		if (o is ILocalReferenceOperation or IParameterReferenceOperation && Look(o, g) is { } kept) return kept is bool set ? One(set ? "always" : "") : kept as List<Term>;
		// `bool on = Config.Instance.drops; if (on) ...`: the question is what it was made from, for the variable is not there when something falls.
		if (o is ILocalReferenceOperation { Local: var once } && o.Type?.SpecialType == SpecialType.System_Boolean && !Rewritten(o, once) && FromLocal(o) is var begins && begins != o) return Terms(begins, g, depth + 1);
		IOperation Last(IOperation b) => Statements(b).Where(s => s is not ILocalFunctionOperation).ToList() is { Count: 1 } l && l[0] is IReturnOperation { ReturnedValue: { } v } ? v : null; bool yes = o.Type?.SpecialType == SpecialType.System_Boolean;
		if (yes && g != null && o is IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals } same && Same(same.LeftOperand, same.RightOperand, g) is { } known) return One(known == (same.OperatorKind == BinaryOperatorKind.Equals) ? "always" : "");
		if (yes && g != null && o is IArrayElementReferenceOperation { Indices: { Length: 1 } nth } inSet && KindsIn(inSet.ArrayReference) is { } kinds && Number1(nth[0], g) is { } which and not (Named or string)) return One(kinds.Contains(Convert.ToInt64(which)) ? "always" : "");
		if (yes && o is IBinaryOperation && o.Syntax.ToString() is var day && Regex.IsMatch(day, @"^\(?DateTime\.Now\.")) { Report.Note(Where(asking), "what is different on one day of the year is as on any other"); return One(""); }
		switch (o)
		{
			case IUnaryOperation { OperatorKind: UnaryOperatorKind.Not } n: return Terms(n.Operand, g, depth + 1) is { } not ? Opposite(not) : null;
			case IBinaryOperation { OperatorKind: BinaryOperatorKind.ConditionalAnd } both when Terms(both.LeftOperand, g, depth + 1) is { } a && Terms(both.RightOperand, g, depth + 1) is { } b: return a.Concat(b).ToList();
			case IBinaryOperation { OperatorKind: BinaryOperatorKind.ConditionalOr } any when Terms(any.LeftOperand, g, depth + 1) is { } a && Terms(any.RightOperand, g, depth + 1) is { } b: return Opposite(Opposite(a).Concat(Opposite(b)).ToList());
			case IInvocationOperation { TargetMethod.Name: "ToDropCondition" } i: return Terms(i.Instance ?? i.Arguments[0].Value, g, depth + 1);
			case IDelegateCreationOperation d: return Terms(d.Target, g, depth + 1);
			case IAnonymousFunctionOperation f: return Last(f.Body) is { } l ? Terms(l, g, depth + 1) : new() { new() { Is = f } };
			case IMethodReferenceOperation { Method: { IsStatic: true, DeclaringSyntaxReferences.Length: 1 } named }: return Last(Inner(named)) is { } l3 && named.MethodKind != MethodKind.LocalFunction && named.Parameters.Length == 0 && Terms(l3, g, depth + 1) is { } plain3 && plain3.All(t => t.Is == null) ? plain3 : new() { new() { Is = o } };
			case IInvocationOperation { TargetMethod: { IsStatic: true, DeclaringSyntaxReferences.Length: 1 } m } i2 when !yes: return i2.Arguments.FirstOrDefault(a => a.Parameter.Type.Name == "Func") is { } fa ? Terms(fa.Value, g, depth + 1) : Last(Body(m)) is { } l2 ? Terms(l2, g, depth + 1) : null;
			case IObjectCreationOperation c when c.Arguments.FirstOrDefault(a => a.Parameter.Type.Name == "Func") is { } a: return Terms(a.Value, g, depth + 1);
			case IObjectCreationOperation c: return c.Type.Name switch { "IsExpert" => One("expert"), "NotExpert" => One("not_expert"), "IsMasterMode" => One("master"), "NotMasterMode" => Opposite(One("master")), "IsHardmode" => One("hardmode"), "IsPreHardmode" => One("before_hardmode"), "DownedPlantera" => One("after_plantera"), "NotFromStatue" => new() { new() { Rust = "!Npc(npc_).is(npc::SPAWNED_FROM_STATUE)" } }, "NotRemixSeed" => Ready("NotRemixWorld"), "RemixSeed" => Ready("RemixWorld"), "ZenithSeedIsUp" => Ready("ZenithWorld"), "ZenithSeedIsNotUp" => Ready("NotZenithWorld"), "DownedAllMechBosses" => new() { new() { Rust = Ready1["DownedMechBossAll"] } }, "PumpkinMoonDropGatingChance" => new() { new() { Rust = "moon_gate(player_, false)" } }, "FrostMoonDropGatingChance" => new() { new() { Rust = "moon_gate(player_, true)" } }, _ => null };
			case IMemberReferenceOperation { Member: { IsStatic: true } m } when !yes:
				if (m.DeclaringSyntaxReferences.Length == 0) return m.ContainingType.Name != "Condition" ? null : m.Name switch { "InExpertMode" => One("expert"), "InClassicMode" => One("not_expert"), "InMasterMode" => One("master"), "Hardmode" => One("hardmode"), "PreHardmode" => One("before_hardmode"), "DownedPlantera" => One("after_plantera"), _ => Ready1.TryGetValue(m.Name, out string r) ? new() { new() { Rust = r } } : null };
				return (First(m) ?? (m is IPropertySymbol p ? Last(Body(p.GetMethod)) : null)) is { } first ? Terms(first, g, depth + 1) : null;
			case IMemberReferenceOperation { Member: var m0 }: if (Saved(m0) is { Of: "world" } mark) return One("after:" + Name + ":" + mark.Name); switch (m0.ContainingType.Name + "." + m0.Name) { case "Main.expertMode": return One("expert"); case "Main.masterMode": return One("master"); case "Main.hardMode": return One("hardmode"); case "NPC.downedPlantBoss": return One("after_plantera"); case "Main.getGoodWorld": return Ready("ForTheWorthyWorld"); case "Main.zenithWorld": return Ready("ZenithWorld"); case "Main.remixWorld": return Ready("RemixWorld"); } break;
		}
		return yes ? new() { new() { Is = o } } : null;
	}
	/// Whether a local variable gets a value anywhere but where it is declared.
	static bool Rewritten(IOperation o, ILocalSymbol v)
	{
		bool It(IOperation x) => Bare(x) is ILocalReferenceOperation l && SymbolEqualityComparer.Default.Equals(l.Local, v); while (o.Parent != null) o = o.Parent;
		return o.Descendants().Any(x => x is IAssignmentOperation w && (It(w.Target) || w.Target is ITupleOperation t && t.Elements.Any(It)) || x is IIncrementOrDecrementOperation u && It(u.Target) || x is IArgumentOperation { Parameter.RefKind: RefKind.Ref or RefKind.Out } a && It(a.Value));
	}
	static List<Term> Ready(string name) => new() { new() { Rust = Ready1[name] } };
	/// `CalamityNPCTypeSets.Skeleton`: the numbers in a list of kinds the mod makes; null: not known.
	HashSet<long> KindsIn(IOperation o) => Bare(o) is IMemberReferenceOperation { Member: { IsStatic: true } m } && First(m) is { } f && Bare(f) is IInvocationOperation { TargetMethod: { Name: "RegisterBoolSet" or "CreateBoolSet" } made } i && i.Arguments.All(a => a.Parameter.Type.SpecialType != SpecialType.System_Boolean || Value(a.Value) is false) && i.Arguments.FirstOrDefault(a => a.Parameter.Type is IArrayTypeSymbol)?.Value is IArrayCreationOperation { Initializer: { } z } && z.ElementValues.Select(Value).ToList() is var all && all.All(v => v is long or int or short) ? all.Select(Convert.ToInt64).ToHashSet() : null;
	static List<Term> Opposite(List<Term> all) => all.Count == 1 ? new() { all[0] is { Word: { } w, Not: false } && Opposites.TryGetValue(w, out string other) ? new() { Word = other } : all[0].Every is { } e && !all[0].Not && e.Count == 1 ? e[0].Opposite() : all[0].Opposite() } : new() { new() { Every = all, Not = true } };
	/// The terms without what is always so; null: never.
	static List<Term> Plain(List<Term> all)
	{
		var r = new List<Term>();
		foreach (var t in all)
		{
			if (t.Every != null) { var inner = Plain(t.Every); if (!t.Not) { if (inner == null) return null; foreach (var x in inner) r.Add(x); } else if (inner == null) continue; else if (inner.Count == 0) return null; else { var turned = Opposite(inner); r.AddRange(turned[0].Every == null ? Plain(turned) is { } p ? p : new() { new() { Word = "" } } : turned); if (r.Any(x => x.Word == "")) return null; } continue; }
			string w = t.Word; if (w != null && t.Not && Opposites.TryGetValue(w, out string other)) { r.Add(new() { Word = other }); w = other; if (w is "" or "always") r.RemoveAt(r.Count - 1); } else if (w is not ("" or "always")) r.Add(t); if (w == "") return null;
		}
		r = r.GroupBy(t => (t.Word, t.Rust, t.Is, t.Not, t.Every)).Select(x => x.First()).ToList(); return r.Any(t => t.Word != null && !t.Not && (Opposites.TryGetValue(t.Word, out string o) && r.Any(x => x.Word == o && !x.Not))) ? null : r;
	}
	/// The words for `when`; null: always.
	string When(List<Term> all)
	{
		if (all.Count == 0) return null; if (all.Count == 1 && all[0] is { Word: { } w, Not: false }) return w;
		string Key(Term t) => (t.Not ? "!" : "") + (t.Word ?? t.Rust ?? (t.Is != null ? t.Is.Syntax.SyntaxTree?.GetHashCode() + ":" + t.Is.Syntax.SpanStart + ":" + t.Is.Syntax.Span.Length : "(" + string.Join("&", t.Every.Select(Key)) + ")")); string key = string.Join("&", all.Select(Key)); int at = asked1.FindIndex(x => x.Key == key); if (at < 0) { at = asked1.Count; asked1.Add((key, all, asking)); } return "asks:" + at;
	}
	/// Whether the mod's variable for another mod is empty: it always is.
	HashSet<ISymbol> absent;
	bool? Settled(IOperation o)
	{
		o = Bare(o); if (o is IUnaryOperation { OperatorKind: UnaryOperatorKind.Not } n) return !Settled(n.Operand);
		if (o is IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals } b && (Nothing(b.LeftOperand) ? b.RightOperand : Nothing(b.RightOperand) ? b.LeftOperand : null) is { } v) return Missing(v) ? b.OperatorKind == BinaryOperatorKind.Equals : null;
		if (o is IIsPatternOperation { Pattern: INegatedPatternOperation { Pattern: IConstantPatternOperation { Value: var zero } } } p1 && Nothing(zero) && Missing(p1.Value)) return false; if (o is IIsPatternOperation { Pattern: IConstantPatternOperation { Value: var zero2 } } p2 && Nothing(zero2) && Missing(p2.Value)) return true;
		if (o is IInvocationOperation { TargetMethod: { IsStatic: true, IsGenericMethod: false, DeclaringSyntaxReferences.Length: 1, ReturnType.SpecialType: SpecialType.System_Boolean, MethodKind: MethodKind.Ordinary } m }) { if (settled.TryGetValue(m, out var was)) return was; settled[m] = null; return settled[m] = Statements(Body(m)).FirstOrDefault() is IConditionalOperation { WhenTrue: var then } c && Settled(c.Condition) == true && Statements(then).FirstOrDefault() is IReturnOperation { ReturnedValue.ConstantValue: { HasValue: true, Value: bool answer } } ? answer : null; }
		return null;
	}
	readonly Dictionary<ISymbol, bool?> settled = new(SymbolEqualityComparer.Default);
	bool Missing(IOperation o)
	{
		o = Bare(o); if (o?.Type?.Name != "Mod") return false; if (o is ILocalReferenceOperation && FromLocal(o) is var from && from != o) return Missing(from); if (o is not IMemberReferenceOperation { Member: { IsStatic: true } m }) return false;
		if (absent == null) { absent = new(SymbolEqualityComparer.Default); foreach (var tree in C.SyntaxTrees) foreach (var call in tree.GetRoot().DescendantNodes().OfType<Microsoft.CodeAnalysis.CSharp.Syntax.InvocationExpressionSyntax>().Where(i => i.Expression.ToString().EndsWith("TryGetMod"))) if (Model(tree).GetOperation(call) is IInvocationOperation i && i.Arguments.Select(a => Bare(a.Value)).OfType<IMemberReferenceOperation>().FirstOrDefault() is { } to) absent.Add(to.Member); }
		return absent.Contains(m);
	}
	/// Rust for one question of `asked1`: `npc_` leaves it, `player_` gets it, either may be -1.
	string Answer(List<Term> all)
	{
		string One(Term t)
		{
			string r; if (t.Every != null) r = "(" + string.Join(" && ", t.Every.Select(One)) + ")"; else if (t.Word != null) r = InRust(t.Word); else if (t.Rust != null) r = t.Rust.Contains("npc_") ? $"(npc_ >= 0 && {t.Rust})" : t.Rust;
			else
			{
				string With(IParameterSymbol p) => p.Type.Name switch { "DropAttemptInfo" => $"let {Id(p.Name)} = Falls {{ npc: Npc(npc_), player: Player(player_) }}; ", "NPC" => $"let {Id(p.Name)} = Npc(npc_); ", "Player" => $"let {Id(p.Name)} = Player(player_); ", _ => throw new Unknown(t.Is, "what this asks for") };
				bool npc = false, player = false; void Of(IOperation body) { foreach (var x in body.DescendantsAndSelf()) { if (x is ILocalReferenceOperation { Local: { IsConst: false } far } && !body.Syntax.Span.Contains(far.Locations[0].SourceSpan)) throw new Unknown(x, "a variable of the method around it"); if (x is IMemberReferenceOperation { Member: { ContainingType.Name: "DropAttemptInfo", Name: var n } }) { npc |= n == "npc"; player |= n == "player"; } npc |= x is IParameterReferenceOperation { Type.Name: "NPC" }; } }
				string Whole(IBlockOperation b) { string was = leave, name = "'w" + within++; leave = name; try { return $"{name}: {{\n{string.Concat(b.Operations.Select(S))}#[allow(unreachable_code)]\n{{ unreachable!() }}\n}}"; } finally { leave = was; } }
				string lets = "", text; var o = t.Is;
				if (o is IAnonymousFunctionOperation f) { Of(f.Body); lets = string.Concat(f.Symbol.Parameters.Select(With)); text = Whole(f.Body); }
				else if (o is IMethodReferenceOperation { Method: var m } && m.MethodKind == MethodKind.LocalFunction) { var b = (IBlockOperation)Inner(m); Of(b); lets = string.Concat(m.Parameters.Select(With)); text = Whole(b); }
				else if (o is IMethodReferenceOperation { Method: var m2 }) { text = Own(m2, null, m2.Parameters.Select(p => p.Type.Name == "DropAttemptInfo" ? "Falls { npc: Npc(npc_), player: Player(player_) }" : throw new Unknown(o, "what this asks for")).ToArray(), o); npc |= m2.Parameters.Length > 0; }
				else { Of(o); lets = string.Concat(o.DescendantsAndSelf().OfType<IParameterReferenceOperation>().Select(p => p.Parameter).Distinct<IParameterSymbol>(SymbolEqualityComparer.Default).Select(With)); text = E(o); }
				r = $"({(npc ? "npc_ >= 0 && " : "")}{(player ? "player_ >= 0 && " : "")}{{ {lets}{text} }})";
			}
			return t.Not ? "!" + r : r;
		}
		return string.Join(" && ", all.Select(One));
	}
	/// The body of a function, also of one inside another.
	IOperation Inner(IMethodSymbol m) => m.MethodKind == MethodKind.LocalFunction ? m.DeclaringSyntaxReferences.FirstOrDefault()?.GetSyntax() is { } d && Model(d.SyntaxTree).GetOperation(d) is ILocalFunctionOperation f ? f.Body : null : Body(m);

	static object Look(IOperation o, Going g) => g == null ? null : o switch { ILocalReferenceOperation l => g.At.GetValueOrDefault(l.Local), IParameterReferenceOperation p => g.At.GetValueOrDefault(p.Parameter), _ => null };
	/// Whether two numbers are the same, where both are known now.
	bool? Same(IOperation a, IOperation b, Going g)
	{
		object x = Number1(a, g), y = Number1(b, g); if (x == null || y == null) return null; if (x is Named or string || y is Named or string) return x is Named n && y is Named k ? n.Key == k.Key : null; return Convert.ToDouble(x) == Convert.ToDouble(y);
	}
	object Number1(IOperation o, Going g) => Bare(o) is IMemberReferenceOperation { Member.Name: "type" or "netID", Instance: { } whose } && Bare(whose) is IParameterReferenceOperation or ILocalReferenceOperation && Look(Bare(whose), g) is OneKind k ? k.Ids[0] : Look(Bare(o), g) is { } kept ? kept is Named or long or int or double or float ? kept : null : Value(o) is { } v and not bool ? v : null;

	/// The rules of a creature or a bag. `row`: whose they are, as in `drops.toml`; `its`: its number, where the method is asked for each kind.
	Fall Rules(IMethodSymbol m, object its, out Emptied taken, HashSet<string> said)
	{
		asking = m; var root = new Fall(); var gone = new HashSet<string>(); taken = new(gone); bool afterRemoval = false; var found = new HashSet<Fall> { root }; var replaced = new List<Fall>(); int deepest = 0;
		void Lost(IOperation at, string why) { if (said.Add(why)) Report.Miss(Where(m), why); }
		void NotYet(IOperation at) => Lost(at, "this drop is not translated yet: " + Short(at.Syntax));
		var g0 = new Going(); foreach (var p in m.Parameters) g0.At[p] = p.Type.Name is "NPCLoot" or "ItemLoot" or "ILoot" or "GlobalLoot" ? root : p.Type.Name is "NPC" or "Item" && its != null ? new OneKind(new() { its }) : null; Run(Body(m), g0); return root;

		Fall Under(List<Term> way, Fall x) { if (way.Count == 0 || x == null) return x; var r = new Fall { If = way.ToList(), At = x.At }; r.Kids.Add(x); return r; }
		void Put(Fall to, string where, Fall x, Going g) { if (to == null || x == null) return; x = Under(g.Way, x); (where switch { "after" => to.After, "missed" => to.Missed, "else" => to.Else, _ => to.Kids }).Add(x); if (found.Contains(to) && afterRemoval) replaced.Add(x); }
		/// A thing with numbers that may depend on something.
		Fall Thing(IOperation at, object item, object often, object least, object most)
		{
			foreach (int n in new[] { 0, 1, 2, 3 }) if (new[] { item, often, least, most }[n] is Either e) { Fall Of(object v) => Thing(at, n == 0 ? v : item, n == 1 ? v : often, n == 2 ? v : least, n == 3 ? v : most); var r = new Fall { If = e.If, At = at }; if (Of(e.Yes) is { } y) r.Kids.Add(y); if (Of(e.No) is { } no) r.Else.Add(no); return r; }
			if (item is Weighed w) (item, least, most) = (w.Item, w.Least, w.Most); var t = often switch { Times x => x, long x when x > 0 => new Times(1, x), int x when x > 0 => new Times(1, x), _ => null }; if (item == null || t == null || least is not (long or int) || most is not (long or int)) { NotYet(at); return null; }
			return new() { Kind = "item", Item = item, Often = (t.A, t.B), Least = Convert.ToInt64(least), Most = Convert.ToInt64(most), At = at };
		}
		List<object> List(object v) => v as List<object>;
		Fall Several(IOperation at, string kind, object often, List<object> all, Going g)
		{
			if (all == null || often is not (Times or long or int) || (often is Times t0 ? t0 : new Times(1, Convert.ToInt64(often))) is not { B: > 0 } t) { NotYet(at); return null; }
			var r = new Fall { Kind = kind, Often = kind == "least" ? (1, 1) : (t.A, t.B), At = at }; foreach (var x in all) { var one = x as Fall ?? Thing(at, x, kind == "least" ? t : 1L, 1L, 1L); if (one != null) r.Kids.Add(one); } return r;
		}
		object Ev(IOperation o, Going g)
		{
			// `GetItems(48, item => item.createTile > -1 && TileID.Sets.BasicChest[item.createTile])`
			if (Bare(o) is IInvocationOperation chosen && chosen.Arguments.Any(x => x.Value.Syntax is Microsoft.CodeAnalysis.CSharp.Syntax.LambdaExpressionSyntax { Body: { } way } && Regex.IsMatch(way.ToString(), @"^\w+\.createTile > -1 && TileID\.Sets\.BasicChest\[\w+\.createTile\]$"))) return new List<object> { "all chests" };
			// `GetItems(36, item => item.createTile == 18)`: all that put such a tile down, the first of them on top.
			if (Bare(o) is IInvocationOperation { Arguments: { Length: >= 2 } } placed && placed.Arguments.OrderBy(x => x.Parameter.Ordinal).ToList() is var pa && Value(pa[0].Value) is int lead && pa[1].Value.Syntax is Microsoft.CodeAnalysis.CSharp.Syntax.LambdaExpressionSyntax { Body: { } which } && Regex.Match(Regex.Replace(which.ToString(), @"\s", ""), @"^(?:\w+\.createTile==(\d+)|\{intcreateTile=\w+\.createTile;return\(createTile==(\d+)(?:\|\|createTile==(\d+))*\)\?true:false;\})$") is { Success: true } said1) return new List<object> { "all that place", lead }.Concat(said1.Groups.Cast<Group>().Skip(1).SelectMany(x => x.Captures).Select(x => (object)int.Parse(x.Value))).ToList();
			o = Bare(o); if (o == null) return null; if (o is ILocalReferenceOperation or IParameterReferenceOperation && Look(o, g) is { } kept) return kept;
			if (o is IConditionalOperation { WhenFalse: { } no } c0) { if (Terms(c0.Condition, g) is not { } t || Plain(t) is not { } p) return Terms(c0.Condition, g) == null ? null : Ev(no, g); return p.Count == 0 ? Ev(c0.WhenTrue, g) : new Either(p, Ev(c0.WhenTrue, g), Ev(no, g)); }
			if (o is IArrayCreationOperation arr) { if (arr.Initializer is { } z) return z.ElementValues.Select(x => Ev(x, g)).ToList(); return arr.DimensionSizes.Length == 1 && Value(arr.DimensionSizes[0]) is { } size ? Enumerable.Repeat<object>(null, Convert.ToInt32(size)).ToList() : null; }
			if (o.ConstantValue is { HasValue: true, Value: null }) return null; if (this.Often(o) is { } f0 && o.Type?.Name == "Fraction") return new Times(f0.Item1, f0.Item2);
			if (o.Type != null && (o.Type.Name.Contains("RuleCondition") || o.Type.AllInterfaces.Any(x => x.Name == "IItemDropRuleCondition") || o.Type.Name == "Func")) return Terms(o, g);
			if (o is IObjectCreationOperation c) return New(c, g); if (o is IInvocationOperation i && !(i.TargetMethod.ContainingType.Name == "ModContent")) return Call(i, g) ?? Value(o);
			if (o is IPropertyReferenceOperation { Property: { IsStatic: true, GetMethod: { DeclaringSyntaxReferences.Length: 1 } get } } && o.Type.Name.Contains("Rule")) return Enter(get, new(), g);
			return Value(o) ?? (o is IFieldReferenceOperation { Field: { IsStatic: true, Type: IArrayTypeSymbol, DeclaringSyntaxReferences.Length: 1 } kept2 } ? Listed(kept2) : null);
		}
		object New(IObjectCreationOperation c, Going g)
		{
			object A(params string[] names) => c.Arguments.FirstOrDefault(a => names.Contains(a.Parameter.Name)) is { } a ? Ev(a.Value, g) : null; object N(object none, params string[] names) => c.Arguments.Any(a => names.Contains(a.Parameter.Name)) ? A(names) : none;
			object often = N(1L, "chanceDenominator", "denominator", "amountDroppedDenominator"), top = N(1L, "chanceNumerator", "numerator"); object rate = often is Either ? often : often is long or int && top is long or int ? new Times(Convert.ToInt64(top), Convert.ToInt64(often)) : null;
			switch (c.Type.Name)
			{
				case "LeadingConditionRule": return Lead(c.Arguments.FirstOrDefault()?.Value, c, g);
				case "WeightedItemStack": { var a = c.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => Ev(x.Value, g)).ToList(); return a[0] == null ? null : a.Count > 3 && a[2] is long or int && a[3] is long or int ? new Weighed(a[0], Convert.ToInt64(a[2]), Convert.ToInt64(a[3])) : a.Count > 2 && a[2] is long or int ? new Weighed(a[0], Convert.ToInt64(a[2]), Convert.ToInt64(a[2])) : a[0]; }
				case "CommonDrop" or "CommonDropNotScalingWithLuck" or "DropPerPlayerOnThePlayer" or "CommonDropWithRerolls" or "ItemDropWithConditionRule" or "DropLocalPerClientAndResetsNPCMoneyTo0": { var x = Thing(c, A("itemId", "itemID"), rate, N(1L, "amountDroppedMinimum"), N(1L, "amountDroppedMaximum")); if (c.Arguments.FirstOrDefault(a => a.Parameter.Type.Name == "IItemDropRuleCondition") is { } on && !on.IsImplicit && !Nothing(on.Value)) { var l = Lead(on.Value, c, g); if (l != null && x != null) l.Kids.Add(x); return l; } return x; }
				case "OneFromOptionsDropRule" or "OneFromOptionsNotScaledWithLuckDropRule": return Several(c, "one", rate, List(A("options")), g);
				case "OneFromRulesRule": return Several(c, "one", rate, List(A("options", "rules")), g);
				case "DropOneByOne" when Bare(FromLocal(c.Arguments.First(a => a.Parameter.Name == "parameters").Value)) is IObjectCreationOperation { Initializer: { } set }:
					{
						long P(string n, long none) => set.Initializers.OfType<ISimpleAssignmentOperation>().FirstOrDefault(x => (x.Target as IMemberReferenceOperation)?.Member.Name == n) is { } x && Value(x.Value) is { } v ? Convert.ToInt64(v) : none; long least = P("MinimumStackPerChunkBase", 0) + P("BonusMinDropsPerChunkPerPlayer", 0), most = P("MaximumStackPerChunkBase", 0) + P("BonusMaxDropsPerChunkPerPlayer", 0);
						return Thing(c, A("itemId"), new Times(P("ChanceNumerator", 1), P("ChanceDenominator", 1)), P("MinimumItemDropsCount", 1) * least, P("MaximumItemDropsCount", 1) * most);
					}
				case "SequentialRulesRule" or "SequentialRulesNotScalingWithLuckRule": return Several(c, "row", rate, List(A("rules")), g);
				case "AlwaysAtleastOneSuccessDropRule": { var all = List(A("rules")); if (all == null) { NotYet(c); return null; } var r = new Fall { Kind = "least", At = c }; r.Kids.AddRange(all.OfType<Fall>()); return r; }
				case "DropBasedOnExpertMode" or "DropBasedOnMasterMode": { var r = new Fall { If = new() { new() { Word = c.Type.Name.Contains("Expert") ? "expert" : "master" } }, At = c }; if (A("ruleForNormalMode", "ruleForDefault") is Fall a) r.Else.Add(a); if (A("ruleForExpertMode", "ruleForMasterMode") is Fall b) r.Kids.Add(b); return r; }
				case "RecipeGroup": return List(Ev(c.Arguments.LastOrDefault(a => a.Parameter.Type is IArrayTypeSymbol)?.Value, g)); default: if (c.Type.Name.Contains("Rule") || c.Type.Name.Contains("Drop")) NotYet(c); return null;
			}
		}
		Fall Lead(IOperation when, IOperation at, Going g)
		{
			if (Terms(when, g) is { } t) return new() { If = t, At = at }; Lost(at, "a drop with a condition the port does not know: " + Short((when ?? at).Syntax)); return new() { If = new() { new() { Word = "" } }, Kind = "lost", At = at };
		}
		object Enter(IMethodSymbol to, Dictionary<ISymbol, object> with, Going g)
		{
			if (deepest > 8 || Body(to) is not { } b) return null; var inner = new Going(); foreach (var (k, v) in with) inner.At[k] = v; inner.Way.AddRange(g.Way); deepest++; try { Run(b, inner); } finally { deepest--; } return inner.Back;
		}
		object Call(IInvocationOperation i, Going g)
		{
			var m1 = i.TargetMethod.ReducedFrom ?? i.TargetMethod; var a = i.Arguments.OrderBy(x => x.Parameter.Ordinal).Select(x => x.Value).ToList(); string f = m1.Name; bool helper = i.Instance == null && a.Count > 0 && m1.IsExtensionMethod; var on = i.Instance ?? (helper ? a[0] : null); if (helper) a.RemoveAt(0);
			var generic = m1.TypeArguments.Length == 1 ? null : (object)null; if (i.TargetMethod.TypeArguments.Length == 1 && Key(i.TargetMethod.TypeArguments[0]) is { } k) generic = new Named(k);
			Fall To() => Ev(on, g) as Fall; object V(int n, object none) => n < a.Count ? Ev(a[n], g) ?? (a[n].ConstantValue is { HasValue: true, Value: null } ? none : null) : none;
			// What stands after the thing itself: how often, how many; `true` and texts are for the lists.
			Fall Counted(int from, object item) { var rest = a.Skip(from).Where(x => x.Type?.SpecialType is not (SpecialType.System_Boolean or SpecialType.System_String) && x.Type?.Name != "Func").Select(x => Ev(x, g)).ToList(); var often = rest.Count > 0 ? rest[0] : 1L; if (rest.Count > 3 && rest[3] is long or int && often is long or int) often = new Times(Convert.ToInt64(rest[3]), Convert.ToInt64(often)); return Thing(i, item, often, rest.Count > 1 ? rest[1] : 1L, rest.Count > 2 ? rest[2] is var most && rest.Count > 1 && most is long or int && rest[1] is long or int && Convert.ToInt64(most) < Convert.ToInt64(rest[1]) ? rest[1] : rest[2] : rest.Count > 1 ? rest[1] : 1L); }
			string where = f switch { "OnSuccess" => "after", "OnFailedRoll" => "missed", "OnFailedConditions" or "AddFail" => "else", "Add" or "Register" or "AddNormalOnly" => "", _ => null };
			switch (f)
			{
				case "RegisterGroup" when m1.ContainingType.Name == "RecipeGroup": if (Value(a[0]) is string food && Food(a[1])) { fed.Add(food); return food; } if (Value(a[0]) is string name && List(Ev(a[1], g)) is { } ids && ids.All(x => x != null)) { if (ids is [string and "all chests"]) { boxes.Add(name); return name; } if (ids is ["all that place", int top, ..]) { placers[name] = (Vanilla("ItemID", top), ids.Skip(2).Cast<int>().ToArray()); return name; } groups[name] = ids.Select(x => Vanilla("ItemID", x)).ToArray(); return name; } return null;
				case "DefineNormalOnlyDropSet": case "DefineConditionalDropSet": { var r = f[6] == 'N' ? new Fall { If = new() { new() { Word = "not_expert" } }, At = i } : Lead(a[0], i, g); Put(To(), "", r, g); return r; }
				case "AddIf" or "AddConditionalPerPlayer": { var r = Lead(a[0], i, g); if (r.Kind != "lost" && Counted(2, V(1, null)) is { } x) r.Kids.Add(x); Put(To(), "", r, g); return r; }
				case "ChangeDropRate" when its != null: { var x = a.Count > 2 && a[1].Type?.Name != "Fraction" ? Thing(i, V(0, null), V(2, null) is long or int && V(1, null) is long or int ? new Times(Convert.ToInt64(V(1, null)), Convert.ToInt64(V(2, null))) : null, 1L, 1L) : Thing(i, V(0, null), V(1, null), 1L, 1L); if (x != null) { gone.Add(Vanilla("ItemID", x.Item)); Put(root, "", x, g); } return null; }
				case "Remove" or "RemoveWhere" or "RemoveAll" when on?.Type?.Name is "ItemLoot" or "NPCLoot" or "ILoot": Removed(f == "Remove" ? string.Join("\n", a[0].DescendantsAndSelf().OfType<IInvocationOperation>().Select(x => x.TargetMethod.DeclaringSyntaxReferences.FirstOrDefault()?.GetSyntax().ToString())) : i.Syntax.ToString()); return null;
				case "RemoveAll" or "Clear" when on?.Type?.Name == "List" && on.Type.ToDisplayString().Contains("IItemDropRule"): Removed(f == "Clear" ? "" : i.Syntax.ToString()); return root; case "Get" or "Find" or "FindLast" or "RemoveAll": return null;
			}
			if (where != null && on != null && (on.Type?.Name.EndsWith("Loot") == true || on.Type?.Name.Contains("Rule") == true || on.Type?.AllInterfaces.Any(x => x.Name == "IItemDropRule") == true || f == "Register"))
			{
				var to = To(); if (to == null) { NotYet(i); return null; } bool hide = i.Arguments.Any(q => q.Parameter.Name == "hideLootReport" && Value(q.Value) is true); void Hide(Fall h) { if (h == null) return; h.Hidden = true; foreach (var k9 in h.Kids.Concat(h.Else).Concat(h.After).Concat(h.Missed)) Hide(k9); } var x = a.Count == 0 ? null : a[0].Type?.SpecialType == SpecialType.System_Int32 ? Counted(1, V(0, null)) : Ev(a[0], g) as Fall; if (x == null) { if (a.Count > 0 && a[0].Type?.SpecialType != SpecialType.System_Int32 && Bare(a[0]) is not (IInvocationOperation or IObjectCreationOperation)) NotYet(i); return to; }
				if (hide) Hide(x); if (f == "AddNormalOnly") { var l = new Fall { If = new() { new() { Word = "not_expert" } }, At = i }; l.Kids.Add(x); x = l; } Put(to, where, x, g); return on.Type.Name.EndsWith("Loot") ? x : f is "Add" or "OnSuccess" or "OnFailedRoll" or "OnFailedConditions" or "AddFail" ? x : to;
			}
			if (m1.ContainingType.Name == "ItemDropRule" || m1.DeclaringSyntaxReferences.Length == 1 && f is "PerPlayer" or "CalamityStyle" or "NormalVsExpertQuantity")
			{
				if (generic != null && f is "Common" or "NotScalingWithLuck" or "PerPlayer") return Counted(0, generic);
				switch (f)
				{
					case "Common" or "NotScalingWithLuck" or "PerPlayer" or "Food" or "DropIfMaster": return Counted(1, V(0, null));
					case "ByCondition": { var r = Lead(a[0], i, g); if (r.Kind != "lost" && Counted(2, V(1, null)) is { } x) r.Kids.Add(x); return r; }
					case "ExpertGetsRerolls" when V(1, null) is long or int && V(2, null) is long or int: { long of = Convert.ToInt64(V(1, null)); int more = Convert.ToInt32(V(2, null)); var (n1, d1) = Ratio(1 - Math.Pow(1 - 1.0 / of, more + 1)); var r = new Fall { If = new() { new() { Word = "expert" } }, At = i }; if (Thing(i, V(0, null), new Times(n1, d1), 1L, 1L) is { } y) r.Kids.Add(y); if (Thing(i, V(0, null), of, 1L, 1L) is { } n) r.Else.Add(n); return r; }
					case "NormalvsExpert" or "NormalVsExpert" or "NormalvsExpertNotScalingWithLuck": { var r = new Fall { If = new() { new() { Word = "expert" } }, At = i }; if (Thing(i, V(0, null), V(2, null), 1L, 1L) is { } y) r.Kids.Add(y); if (Thing(i, V(0, null), V(1, null), 1L, 1L) is { } n) r.Else.Add(n); return r; }
					case "NormalVsExpertQuantity" when a.Count >= 6: { var r = new Fall { If = new() { new() { Word = "expert" } }, At = i }; if (Thing(i, V(0, null), V(1, null), V(4, 1L), V(5, 1L)) is { } y) r.Kids.Add(y); if (Thing(i, V(0, null), V(1, null), V(2, 1L), V(3, 1L)) is { } n) r.Else.Add(n); return r; }
					case "MasterModeCommonDrop" or "MasterModeDropOnAllPlayers": { var r = new Fall { If = new() { new() { Word = "master" } }, At = i }; if (Counted(1, V(0, null)) is { } x) r.Kids.Add(x); return r; }
					case "BossBag" or "BossBagByCondition": { var r = f == "BossBag" ? new Fall { At = i } : Lead(a[0], i, g); r.If = r.If.Append(new() { Word = "expert" }).ToList(); if (Thing(i, V(a.Count - 1, null), 1L, 1L, 1L) is { } x) { x.Each = true; r.Kids.Add(x); } return r; }
					case "CoinsBasedOnNPCValue": return V(0, null) is { } who && Vanilla("NPCID", who) is { } coins ? new Fall { Kind = "item", CoinsOf = coins, At = i } : null;
					case "CalamityStyle": return Several(i, "least", V(0, null), List(V(a.Count - 1, null)), g);
					case "OneFromOptions" or "OneFromOptionsNotScalingWithLuck": return Several(i, "one", V(0, null), List(V(a.Count - 1, null)), g);
					case "OneFromOptionsWithNumerator" or "OneFromOptionsNotScalingWithLuckWithX" when V(0, null) is long or int && V(1, null) is long or int: return Several(i, "one", new Times(Convert.ToInt64(V(1, null)), Convert.ToInt64(V(0, null))), List(V(a.Count - 1, null)), g);
					case "FewFromOptions" when V(0, null) is long or int && V(1, null) is long or int && List(V(a.Count - 1, null)) is { Count: > 0 } few: { var r = new Fall { At = i }; foreach (var x in few) if (Thing(i, x, new Times(Math.Min(Convert.ToInt64(V(0, null)), few.Count), few.Count * Convert.ToInt64(V(1, null))), 1L, 1L) is { } y) r.Kids.Add(y); Lost2("several things of which some fall: each falls by itself, as often as before"); return r; }
					case "SequentialRules" or "SequentialRulesNotScalingWithLuck": return Several(i, "row", V(0, null), List(V(a.Count - 1, null)), g);
					case "AlwaysAtleastOneSuccess": { var r = new Fall { Kind = "least", At = i }; r.Kids.AddRange((List(V(0, null)) ?? new()).OfType<Fall>()); return r; }
				}
				NotYet(i); return null;
			}
			// A helper of the mod's own.
			if (m1.DeclaringSyntaxReferences.Length == 1 && m1.IsStatic && (m1.ReturnType.Name.Contains("Rule") || m1.Parameters.Any(p => p.Type.Name is "NPCLoot" or "ItemLoot" or "ILoot" or "LeadingConditionRule" or "IItemDropRule") || m1.ReturnType.Name == "RecipeGroup"))
			{
				string text = m1.DeclaringSyntaxReferences[0].GetSyntax().ToString(); if (m1.ReturnsVoid && Regex.IsMatch(f, "^Remove")) { Removed(text); return null; }
				var with = new Dictionary<ISymbol, object>(SymbolEqualityComparer.Default); foreach (var x in i.Arguments) with[m1.Parameters[x.Parameter.Ordinal]] = Ev(x.Value, g); if (i.TargetMethod.ReducedFrom != null) return null; return Enter(m1, with, g);
			}
			return null;
		}
		void Lost2(string what) => Report.Note(Where(m), what);
		/// What a step takes out says which things it looks for; where it says none, it is what is put in its place.
		void Removed(string text) { Close(); var ids = Regex.Matches(text, @"(?:itemId: |(?:itemId|dropIds\[\w+\]) == )(\d+)").Select(x => long.Parse(x.Groups[1].Value)).Select(x => Vanilla("ItemID", x)).Where(x => x != null).ToList(); foreach (string x in ids) gone.Add(x); if (ids.Count == 0) afterRemoval = true; }
		void Close() { if (!afterRemoval) return; afterRemoval = false; void All(Fall f) { if (f.Item != null && f.Item is not Named && Vanilla("ItemID", f.Item) is { } v) gone.Add(v); foreach (var x in f.Kids.Concat(f.Else).Concat(f.After).Concat(f.Missed)) All(x); } foreach (var x in replaced) All(x); replaced.Clear(); }
		void Run(IOperation b, Going g)
		{
			foreach (var s in b is IBlockOperation k ? k.Operations.AsEnumerable() : new[] { b })
			{
				if (g.Done) return; if (deepest == 0 && s is not (IVariableDeclarationGroupOperation or IExpressionStatementOperation { Operation: ISimpleAssignmentOperation }) && afterRemoval && replaced.Count > 0) Close();
				switch (s)
				{
					case null or IEmptyOperation or ILocalFunctionOperation: break; case IBlockOperation inner: Run(inner, g); break;
					case IVariableDeclarationGroupOperation d: foreach (var x in d.Declarations.SelectMany(y => y.Declarators)) if (x.GetVariableInitializer()?.Value is { } v) g.At[x.Symbol] = Ev(v, g); break;
					case IExpressionStatementOperation { Operation: ISimpleAssignmentOperation w }:
						if (Bare(w.Target) is IArrayElementReferenceOperation { Indices: { Length: 1 } n } cell) { if (Ev(cell.ArrayReference, g) is List<object> all && Value(n[0]) is { } at && Convert.ToInt32(at) < all.Count) all[Convert.ToInt32(at)] = Ev(w.Value, g); }
						else if (Bare(w.Target) is ILocalReferenceOperation l) g.At[l.Local] = Ev(w.Value, g); else if (Bare(w.Target) is IMemberReferenceOperation to && Ev(w.Value, g) is var given) { if (given is string grouped) groupOf[to.Member] = grouped; else if (given is List<object> many) lists1[to.Member] = many; } break;
					case IExpressionStatementOperation e: { var i = Bare(e.Operation) as IInvocationOperation; if (i == null) { if (Bare(e.Operation) is not IObjectCreationOperation { Type.Name: "Fraction" }) NotYet(s); break; } int before = said.Count, notes = Report.Lost.Count; var r = Call(i, g); if (r == null && before == said.Count && notes == Report.Lost.Count && !Regex.IsMatch(i.TargetMethod.Name, "^(Remove|ChangeDropRate|Add|Define|Modify|Register|Init)")) NotYet(s); break; }
					case IReturnOperation { ReturnedValue: var v }: g.Back = v == null ? null : Ev(v, g); g.Done = true; break;
					case IConditionalOperation c:
						{
							// One of vanilla's rules is looked for, to put something into it: what goes in there has that one's condition.
							if (its != null && c.Condition.DescendantsAndSelf().Select(x => x switch { IRecursivePatternOperation r => r.DeclaredSymbol, IDeclarationPatternOperation q => q.DeclaredSymbol, _ => null }).LastOrDefault(x => x is ILocalSymbol { Type.Name: "LeadingConditionRule" } && !c.Condition.DescendantsAndSelf().OfType<IAnonymousFunctionOperation>().Any(y => y.Syntax.Span.Contains(x.Locations[0].SourceSpan))) is { } vanillas)
							{
								var into = new Fall { At = c }; if (c.Condition.Syntax.ToString() is var looks && (looks.Contains("NotExpert") || looks.Contains("FirstTimeKilling"))) into.If.Add(new() { Word = "not_expert" }); else { NotYet(s); break; } root.Kids.Add(Under(g.Way, into)); found.Add(into); g.At[vanillas] = into; Run(c.WhenTrue, g); break;
							}
							var t = Terms(c.Condition, g); var p = t == null ? null : Plain(t); if (t == null) { NotYet(s); break; } if (p == null) { if (c.WhenFalse != null) Run(c.WhenFalse, g); break; } if (p.Count == 0) { Run(c.WhenTrue, g); break; }
							// A list of the mod's by the number of the creature cannot be asked here.
							if (its != null && p.Any(x => x.Is != null && x.Is.DescendantsAndSelf().Any(y => y is IParameterReferenceOperation { Type.Name: "NPC" or "Item" } && y.Parent is IMemberReferenceOperation { Member.Name: "type" }))) { NotYet(s); break; }
							g.Way.AddRange(p); Run(c.WhenTrue, g); g.Way.RemoveRange(g.Way.Count - p.Count, p.Count); if (c.WhenFalse != null) { var no = Opposite(p); g.Way.AddRange(no); Run(c.WhenFalse, g); g.Way.RemoveRange(g.Way.Count - no.Count, no.Count); } break;
						}
					case ISwitchOperation w:
						{
							object what = Number1(w.Value, g); if (what == null) { NotYet(s); break; } var hit = w.Cases.FirstOrDefault(c => c.Clauses.OfType<ISingleValueCaseClauseOperation>().Any(q => Value(q.Value) is { } v && (v is Named n ? what is Named n2 && n.Key == n2.Key : what is not Named && Convert.ToDouble(v) == Convert.ToDouble(what)))) ?? w.Cases.FirstOrDefault(c => c.Clauses.Any(q => q is IDefaultCaseClauseOperation));
							if (hit != null) foreach (var x in hit.Body) { if (x is IBranchOperation || g.Done) break; Run(x, g); } Close(); break;
						}
					// Everything another creature leaves.
					case IForEachLoopOperation { Collection: var from } each when Bare(from) is IInvocationOperation { TargetMethod.Name: "GetRulesForNPCID" } rules && Vanilla("NPCID", Value(rules.Arguments.First(q => q.Parameter.Ordinal == 0).Value)) is { } other && Statements(each.Body).ToList() is { Count: 1 } one && one[0] is IExpressionStatementOperation { Operation: IInvocationOperation { TargetMethod.Name: "Add" } put } && each.Locals.Length == 1 && put.Arguments.Any(q => Bare(q.Value) is ILocalReferenceOperation l && SymbolEqualityComparer.Default.Equals(l.Local, each.Locals[0])): Put(root, "", new Fall { Kind = "copy", CoinsOf = other, At = each }, g); break;
					// One of vanilla's rules gets another chance.
					case IForEachLoopOperation each when its != null && each.Body.Descendants().OfType<IRecursivePatternOperation>().FirstOrDefault(q => q.MatchedType?.Name == "CommonDrop") is { } like && Regex.Match(like.Syntax.ToString(), @"itemId: (\d+)") is { Success: true } thing && each.Body.Descendants().OfType<ISimpleAssignmentOperation>().ToList() is { Count: 1 } set1 && set1[0].Target is IMemberReferenceOperation { Member.Name: "chanceDenominator" } && Value(set1[0].Value) is { } rarer and not (Named or string): { long id = long.Parse(thing.Groups[1].Value); gone.Add(Vanilla("ItemID", id)); Put(root, "", Thing(each, id, rarer, 1L, 1L), g); break; }
					case IBranchOperation: break; case ITryOperation y: Run(y.Body, g); break; default: NotYet(s); break;
				}
			}
			if (deepest == 0) Close();
		}
	}
	/// A list the mod fills when its class starts.
	readonly Dictionary<ISymbol, List<object>> lists1 = new(SymbolEqualityComparer.Default); readonly HashSet<ISymbol> started = new(SymbolEqualityComparer.Default);
	List<object> Listed(IFieldSymbol f)
	{
		if (started.Add(f.ContainingType) && f.ContainingType.StaticConstructors.FirstOrDefault(c => c.DeclaringSyntaxReferences.Length == 1) is { } start) { int lost = Report.Lost.Count; var was = asking; Rules(start, null, out _, new()); asking = was; Report.Lost.RemoveRange(lost, Report.Lost.Count - lost); }
		return lists1.GetValueOrDefault(f);
	}
	/// The recipe groups the mod makes, by name, and which of its variables stands for one.
	readonly Dictionary<string, string[]> groups = new(); readonly Dictionary<ISymbol, string> groupOf = new(SymbolEqualityComparer.Default); bool grouped;
	void ReadGroups()
	{
		if (grouped) return; grouped = true;
		foreach (var tree in C.SyntaxTrees) foreach (var d in tree.GetRoot().DescendantNodes().OfType<Microsoft.CodeAnalysis.CSharp.Syntax.InvocationExpressionSyntax>().Where(i => i.Expression.ToString().EndsWith("RecipeGroup.RegisterGroup")).Select(i => i.Ancestors().OfType<Microsoft.CodeAnalysis.CSharp.Syntax.MethodDeclarationSyntax>().FirstOrDefault()).Where(x => x != null).Distinct().ToList())
			if (Model(tree).GetDeclaredSymbol(d) is IMethodSymbol m) { int lost = Report.Lost.Count; var was = asking; Rules(m, null, out _, new()); asking = was; Report.Lost.RemoveRange(lost, Report.Lost.Count - lost); }
	}

	/// `foreach (item in ContentSamples.ItemsByType) if (BuffID.Sets.IsWellFed[item.buffType]) list.Add(item.type);`: a group of all food.
	bool Food(IOperation o)
	{
		o = Bare(FromLocal(o)); return o is IInvocationOperation { TargetMethod: { IsStatic: true, DeclaringSyntaxReferences.Length: 1 } m } && Body(m) is { } b && b.Descendants().OfType<ILoopOperation>().ToList() is { Count: 1 } l && l[0] is IForEachLoopOperation f && f.Collection.Syntax.ToString().EndsWith("ContentSamples.ItemsByType") && f.Body.Descendants().OfType<IConditionalOperation>().ToList() is { Count: 1 } c && Regex.IsMatch(c[0].Condition.Syntax.ToString(), @"^BuffID\.Sets\.IsWellFed\[\w+\.buffType\]$") && c[0].WhenFalse == null;
	}

	/// Writes the rules of `m` down. `key`: "npc" or "from"; `whose`: its name; `its`: its number, where one method speaks of all.
	void Loot(IMethodSymbol m, string key, string whose, object its, HashSet<string> said)
	{
		var root = Rules(m, its, out var taken, said); bool bag = key == "from"; int words = 0; string at = null; var seen = new HashSet<string>();
		void Flat(Fall f, List<Term> when, double much, (string Word, bool Least)? group)
		{
			var both = when.Concat(f.If).ToList(); if (f.If.Count > 0 && f.Else.Count > 0 && Plain(when.Concat(Opposite(f.If)).ToList()) is { } not) foreach (var x in f.Else) Flat(x, not, much, null); if (Plain(both) is not { } now || f.Kind == "lost") return;
			double rate = (double)f.Often.A / f.Often.B, all = much * rate; if (f.After.Count + f.Missed.Count > 0 && rate < 1) Report.Note(Where(m), "what falls after or instead of something else falls by itself, as often as before"); foreach (var x in f.After) Flat(x, now, much * Chance(f), null); foreach (var x in f.Missed) Flat(x, now, much * (1 - Chance(f)), null);
			switch (f.Kind)
			{
				case "item": Row(f, now, all, much, group); break;
				case "copy": if (now.Count > 0) { Report.Miss(Where(m), "what another creature leaves, under a condition"); break; } Add("drops.toml", "drop", new Table { [key] = whose, ["all_of"] = f.CoinsOf }); Report.Did("drops"); break;
				case "one": case "least":
					bool simple = f.Kids.Count > 1 && f.Kids.All(x => x.Kind == "item" && x.If.Count + x.After.Count + x.Missed.Count == 0) && (f.Kind == "one" || much >= 1); string word = simple ? "g" + words++ : null; if (!simple && f.Kids.Count > 1) Report.Note(Where(m), "several things of which one falls: each falls by itself, as often as before");
					foreach (var x in f.Kids) Flat(x, now, f.Kind == "least" ? much : simple ? all : all / f.Kids.Count, simple ? (word, f.Kind == "least") : null); break;
				case "row": { double left = all; foreach (var x in f.Kids) { Flat(x, now, left, null); left *= 1 - Chance(x); if (left <= 0) break; } break; }
				default: foreach (var x in f.Kids) Flat(x, now, much, null); break;
			}
		}
		double Chance(Fall f) => f.Kind switch { "item" => Math.Min(1, (double)f.Often.A / f.Often.B), "one" => (double)f.Often.A / f.Often.B * (f.Kids.Count == 0 ? 0 : f.Kids.Average(Chance)), "row" => (double)f.Often.A / f.Often.B * (1 - f.Kids.Aggregate(1.0, (a, x) => a * (1 - Chance(x)))), "" => 1, _ => f.Kids.Count == 0 ? 0 : 1 };
		void Row(Fall f, List<Term> when, double all, double much, (string Word, bool Least)? group)
		{
			string item = f.CoinsOf == null ? Vanilla("ItemID", f.Item) : null; if (item == null && f.CoinsOf == null) { if (said.Add("item" + Short(f.At.Syntax))) Report.Miss(Where(m), "this drop is not translated yet: " + Short(f.At.Syntax)); return; } if (f.CoinsOf != null && !bag) return;
			if (all <= 0) return; (long a, long b) = much == 1 ? (Math.Min(f.Often.A, f.Often.B), f.Often.B) : Ratio(Math.Min(1, all)); var o = new Table { [key] = whose }; if (item != null) o["item"] = item; else o["coins_of"] = f.CoinsOf; o["chance"] = new Plain($"[{a}, {b}]"); if (item != null) o["stack"] = new Plain($"[{Math.Max(1, f.Least)}, {Math.Max(Math.Max(1, f.Least), f.Most)}]");
			if (group is { } g) o[g.Least ? "least_one" : "one_of"] = g.Word; if (When(when) is { } w) o["when"] = w; if (f.Each && !bag) o["each"] = true; if (f.Hidden && !bag && o.Has("when")) o["hidden"] = true; Add("drops.toml", "drop", o); Report.Did("drops"); at = item;
		}
		// What is taken out of vanilla's: a choice with one of these in it goes whole.
		void Choice(Fall f) { if (f.Kind is "one" or "least" && f.Kids.Select(x => x.Item is Named ? null : Vanilla("ItemID", x.Item)).ToList() is var all && all.Any(x => x != null && taken.Ids.Contains(x))) foreach (string x in all) if (x != null) taken.Ids.Add(x); foreach (var x in f.Kids.Concat(f.Else)) Choice(x); }
		Choice(root); if (its != null) foreach (string x in taken.Ids.Where(x => x != null)) Add("drops.toml", "remove", new Table { [key] = whose, ["item"] = x });
		Flat(root, new(), 1, null);
	}
	static (long, long) Ratio(double p) { long of = 1; while (of < 1_000_000 && Math.Abs(p * of - Math.Round(p * of)) > 1e-9 * of) of = of < 2000 ? of + 1 : of * 10; of = Math.Min(of, 1_000_000); return (Math.Max(1, (long)Math.Round(p * of)), of); }

	/// A method that speaks of every creature or every bag, by its number.
	void LootOfAll(IMethodSymbol m, string key)
	{
		inFile.Add(m); if (Body(m) is not { } b) return; var ids = new SortedSet<long>(); var said = new HashSet<string>(); string of = key == "npc" ? "NPCID" : "ItemID";
		foreach (var q in b.DescendantsAndSelf().OfType<ISingleValueCaseClauseOperation>()) if (Value(q.Value) is long or int or short) ids.Add(Convert.ToInt64(Value(q.Value)));
		foreach (var q in b.DescendantsAndSelf().OfType<IBinaryOperation>().Where(x => x.OperatorKind == BinaryOperatorKind.Equals && Bare(x.LeftOperand) is IMemberReferenceOperation { Member.Name: "type", Instance: { } w } && Bare(w) is IParameterReferenceOperation)) if (Value(q.RightOperand) is long or int or short) ids.Add(Convert.ToInt64(Value(q.RightOperand)));
		foreach (var q in b.DescendantsAndSelf().OfType<IArrayElementReferenceOperation>()) if (KindsIn(q.ArrayReference) is { } kinds) ids.UnionWith(kinds);
		foreach (long id in ids) if (Vanilla(of, id) is { } name) Loot(m, key, name, id, said);
	}
	/// What a new character has.
	void Starts(IMethodSymbol m)
	{
		inFile.Add(m); if (Body(m) is not { } b) return;
		foreach (var r in b.Descendants().OfType<IReturnOperation>().Where(r => r.ReturnedValue != null && !r.Ancestors1().Any(x => x is ILocalFunctionOperation)))
		{
			if (r.Kind == OperationKind.YieldBreak) continue; var made = r.Kind == OperationKind.YieldReturn ? new List<IOperation> { r.ReturnedValue } : Bare(FromLocal(r.ReturnedValue)) is IArrayCreationOperation { Initializer: { } z } ? z.ElementValues.ToList() : null; if (made == null) { Report.Miss(Where(m), "not translated yet: " + Short(r.Syntax)); continue; }
			foreach (var x in made) { var parts = Bare(FromLocal(x)) switch { IObjectCreationOperation { Type.Name: "Item" } c => c.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => a.Value).ToList(), IInvocationOperation i => i.Arguments.OrderBy(a => a.Parameter.Ordinal).Select(a => a.Value).ToList(), _ => new() }; if (r.Ancestors1().OfType<IConditionalOperation>().Any(c => c.Condition.DescendantsAndSelf().Any(d => d is IMemberReferenceOperation)) || parts.Count == 0 || Vanilla("ItemID", Value(parts[0])) is not { } item) { Report.Miss(Where(m), "something a new character has: " + Short(x.Syntax)); continue; } var o = new Table { ["item"] = item }; if (parts.Count > 1 && Value(parts[1]) is long or int) o["stack"] = Value(parts[1]); Add("drops.toml", "start", o); Report.Did("things of new characters"); }
		}
	}
	/// What a boss leaves to heal with.
	void Potion(INamedTypeSymbol t, IMethodSymbol m)
	{
		inFile.Add(m); var all = Body(m)?.Descendants().OfType<ISimpleAssignmentOperation>().Where(s => s.Target is IParameterReferenceOperation { Type.SpecialType: SpecialType.System_Int32 }).ToList(); if (all == null || all.Count == 0) return;
		var plain = all.Where(s => !s.Ancestors1().Any(x => x is IConditionalOperation or ISwitchOperation or ILoopOperation)).ToList(); if (all.Count != 1 || plain.Count != 1) Report.Note(Where(m), "which potion it leaves depends on something: it is always the same one"); if ((plain.LastOrDefault() ?? all[0]) is { } s1 && Vanilla("ItemID", Value(s1.Value)) is { } item) { Add("drops.toml", "potion", new Table { ["npc"] = Name + ":" + Names[t], ["item"] = item }); Report.Did("potions of bosses"); } else Report.Miss(Where(m), "not translated yet: " + Short(all[0].Syntax));
	}
}
static class Upwards { public static IEnumerable<IOperation> Ancestors1(this IOperation o) { for (var p = o.Parent; p != null; p = p.Parent) yield return p; } }
