// Calamity (and others that do as it does) keeps what it changes in vanilla's items in a table of small rules: `table.Add(406, Do(DamageExact(66), UseExact(7)))`.
// Each rule says plainly what it sets, so the table becomes `[[change]]` in items.toml, which the window knows too.
using System; using System.Collections.Generic; using System.Globalization; using System.Linq; using System.Text;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	static readonly HashSet<string> Changeable = new() { "damage", "defense", "crit", "knock_back", "mana", "use_time", "use_animation", "reuse_delay", "shoot_speed", "scale", "tile_boost", "pick", "axe", "hammer", "max_stack", "value", "consumable", "use_turn", "auto_reuse" };
	static bool IsRule(ITypeSymbol t) => t is INamedTypeSymbol { TypeKind: TypeKind.Interface, DeclaringSyntaxReferences.Length: > 0 } i && i.GetMembers("ApplyTweak").OfType<IMethodSymbol>().Any(m => m.Parameters.Length == 1 && m.Parameters[0].Type.Name is "Item" or "Projectile");
	static readonly HashSet<string> ShotChanges = new() { "penetrate", "time_left", "extra_updates", "armor_penetration", "scale", "tile_collide", "ignore_water", "uses_local_npc_immunity", "local_npc_hit_cooldown", "uses_id_static_npc_immunity", "id_static_npc_hit_cooldown" };
	static string RuleName(string n) => n switch { "usesLocalNPCImmunity" => "uses_local_npc_immunity", "localNPCHitCooldown" => "local_npc_hit_cooldown", "usesIDStaticNPCImmunity" => "uses_id_static_npc_immunity", "idStaticNPCHitCooldown" => "id_static_npc_hit_cooldown", "maxPenetrate" => "", _ => Snake(n) };
	void Tweaks()
	{
		if (C.GetSymbolsWithName("ApplyTweak", SymbolFilter.Member).OfType<IMethodSymbol>().FirstOrDefault(m => IsRule(m.ContainingType)) is not { } rule) return; int items = 0; bool shots = false;
		foreach (var d in C.SyntaxTrees.SelectMany(t => t.GetRoot().DescendantNodes().OfType<InvocationExpressionSyntax>()).Where(i => i.Expression is MemberAccessExpressionSyntax { Name.Identifier.ValueText: "Add" } && i.ArgumentList.Arguments.Count == 2))
		{
			if (Model(d.SyntaxTree).GetOperation(d) is not IInvocationOperation { Arguments: { Length: 2 } a } || a[1].Parameter.Type is not IArrayTypeSymbol { ElementType: { } e } || !IsRule(e) || Value(a[0].Value) is not { } key) continue;
			bool shot = e.GetMembers("ApplyTweak").OfType<IMethodSymbol>().First().Parameters[0].Type.Name == "Projectile"; Report.Quiet.Add("the type " + e.ToDisplayString()); long n = Convert.ToInt64(key); if (!ids[shot ? "ProjectileID" : "ItemID"].TryGetValue(n, out string name)) continue; var set = new SortedDictionary<string, string>(StringComparer.Ordinal);
			try { foreach (var r in Rules(a[1].Value, new(SymbolEqualityComparer.Default))) Apply(r.Of, r.With, set, (shot ? "projectile " : "item ") + name, shot); } catch (Unknown x) { Report.Miss("the change of " + name, x.Message); }
			if (set.Count == 0) continue; To(shot ? "projectiles.toml" : "items.toml").Append($"[[change]]\n{(shot ? "projectile" : "item")} = \"{name}\"\n" + string.Concat(set.Select(s => $"{s.Key} = {s.Value}\n"))); if (shot) shots = true; else items++; Report.Did(shot ? "changes of vanilla's projectiles" : "changes of vanilla's items");
		}
		if (items > 0) Report.Note(rule.ContainingType.Name, "what its rules do to vanilla's items stands in items.toml"); if (shots) Report.Note("projectiles", "what its rules do to vanilla's projectiles stands in projectiles.toml");
	}
	/// A number worked out from what is known: `iframes * (extraUpdates + 1)`.
	static object Reckoned(IOperation o, Dictionary<ISymbol, object> known)
	{
		object R(IOperation x) => Reckoned(x, known); static double D(object v) => Convert.ToDouble(v, CultureInfo.InvariantCulture); object As(double v, ITypeSymbol t) => t.SpecialType switch { SpecialType.System_Single => (float)v, SpecialType.System_Double => v, SpecialType.System_Int32 => (int)v, _ => null };
		if (o.ConstantValue is { HasValue: true, Value: { } c }) return c;
		switch (o)
		{
			case IParameterReferenceOperation p: return known.GetValueOrDefault(p.Parameter); case IParenthesizedOperation p: return R(p.Operand);
			case IConversionOperation v: return R(v.Operand) is { } from and not string and not bool ? As(D(from), v.Type) ?? from : R(v.Operand);
			case IUnaryOperation { OperatorKind: UnaryOperatorKind.Minus } u: return R(u.Operand) is { } n ? As(-D(n), u.Type) : null; case IConditionalOperation { WhenFalse: { } no } i: return R(i.Condition) is bool yes ? R(yes ? i.WhenTrue : no) : null;
			case IBinaryOperation b when R(b.LeftOperand) is { } l && R(b.RightOperand) is { } r && l is not (string or bool) && r is not (string or bool):
				double x = D(l), y = D(r); return b.OperatorKind switch { BinaryOperatorKind.Add => As(x + y, b.Type), BinaryOperatorKind.Subtract => As(x - y, b.Type), BinaryOperatorKind.Multiply => As(x * y, b.Type), BinaryOperatorKind.Divide when y != 0 => As(x / y, b.Type), BinaryOperatorKind.LessThan => x < y, BinaryOperatorKind.LessThanOrEqual => x <= y, BinaryOperatorKind.GreaterThan => x > y, BinaryOperatorKind.GreaterThanOrEqual => x >= y, BinaryOperatorKind.Equals => x == y, BinaryOperatorKind.NotEquals => x != y, _ => (object)null };
		}
		return null;
	}
	/// The rules an expression makes, each with what its constructor has kept.
	IEnumerable<(INamedTypeSymbol Of, Dictionary<string, object> With)> Rules(IOperation o, Dictionary<ISymbol, object> known)
	{
		o = Bare(o); object V(IOperation v) => Reckoned(v, known) ?? Value(v) ?? throw new Unknown(v, "a value that is not fixed");
		switch (o)
		{
			case IArrayCreationOperation { Initializer: { } all }: return all.ElementValues.SelectMany(x => Rules(x, known)).ToList();
			case IArrayCreationOperation: return Array.Empty<(INamedTypeSymbol, Dictionary<string, object>)>();
			case IConditionalOperation { Condition: IMemberReferenceOperation { Member: { IsStatic: true, Name: var world } }, WhenFalse: { } else1 }: Report.Note("rules", $"`{world}` is taken as false"); return Rules(else1, known);
			case ILocalReferenceOperation l when l.Local.DeclaringSyntaxReferences[0].GetSyntax() is VariableDeclaratorSyntax { Initializer.Value: { } first } v: return Rules(Model(v.SyntaxTree).GetOperation(first), known);
			case IPropertyReferenceOperation { Property.GetMethod: { } g } when Body(g) is { } b: return b.DescendantsAndSelf().OfType<IReturnOperation>().Take(1).SelectMany(r => Rules(r.ReturnedValue, known)).ToList();
			case IFieldReferenceOperation { Field: { IsStatic: true } f } when First(f) is { } first: return Rules(first, known);
			case IInvocationOperation i:
			{
				if (i.TargetMethod.Name == "Do" || i.TargetMethod.Parameters is { Length: 1 } ps && ps[0].IsParams) return Rules(i.Arguments[0].Value, known); var b = Body(i.TargetMethod) ?? (i.TargetMethod.DeclaringSyntaxReferences.FirstOrDefault()?.GetSyntax() is LocalFunctionStatementSyntax { Body: { } text } inner ? Model(inner.SyntaxTree).GetOperation(text) : null) ?? throw new Unknown(i, "a rule that is not known");
				var with = i.Arguments.ToDictionary(a => (ISymbol)a.Parameter.OriginalDefinition, a => V(a.Value), SymbolEqualityComparer.Default); return b.DescendantsAndSelf().OfType<IReturnOperation>().Take(1).SelectMany(r => Rules(r.ReturnedValue, with)).ToList();
			}
			case IObjectCreationOperation { Type: INamedTypeSymbol t, Constructor: { } c } n:
			{
				var kept = new Dictionary<string, object>(); var with = n.Arguments.ToDictionary(a => (ISymbol)a.Parameter, a => V(a.Value), SymbolEqualityComparer.Default);
				foreach (var m in Members(t)) if (First(m)?.ConstantValue is { HasValue: true } v) kept[m.Name] = v.Value;
				if (c.DeclaringSyntaxReferences.FirstOrDefault()?.GetSyntax() is ConstructorDeclarationSyntax d && Model(d.SyntaxTree).GetOperation(d) is { } body) foreach (var s in body.Descendants().OfType<ISimpleAssignmentOperation>()) if (Bare(s.Target) is IMemberReferenceOperation { Member: var to } && Bare(s.Value) is IParameterReferenceOperation p && with.TryGetValue(p.Parameter, out var v)) kept[to.Name] = v;
				return new[] { (t, kept) };
			}
		}
		throw new Unknown(o, "a rule that is not known");
	}
	void Apply(INamedTypeSymbol rule, Dictionary<string, object> with, SortedDictionary<string, string> set, string who, bool shot)
	{
		if (Own(rule, "ApplyTweak") is not { } m || Body(m) is not { } b) return; static string Text(object v) => v is bool f ? f ? "true" : "false" : Convert.ToString(v, CultureInfo.InvariantCulture) is var s && v is float or double && !s.Contains('.') && !s.Contains('E') ? s + ".0" : Convert.ToString(v, CultureInfo.InvariantCulture);
		object Of(IOperation o) => Bare(o) is IMemberReferenceOperation { Member: { ContainingType: var c } x } && Same1(c, rule) && with.TryGetValue(x.Name, out var k) ? k : Bare(o).ConstantValue is { HasValue: true } v ? v.Value : null; int done = 0;
		string Field(IOperation o) => Bare(o) is IMemberReferenceOperation { Member: { ContainingType.Name: "Item" or "Projectile", Name: var n } } ? shot ? RuleName(n) : Snake(n) : null;
		foreach (var s in b.Descendants().OfType<IAssignmentOperation>().Where(s => !Clamps(s)))
		{
			if (Bare(s.Target) is IArrayElementReferenceOperation { ArrayReference: IFieldReferenceOperation { Field.Name: var list } } && list.StartsWith("Yoyos") && Of(s.Value) is { } yo) { set[list switch { "YoyosLifeTimeMultiplier" => "yoyo_seconds", "YoyosMaximumRange" => "yoyo_range", _ => "yoyo_speed" }] = Text(yo); done++; continue; }
			string f = Field(s.Target); string v = null; if (shot && Bare(s.Target) is IPropertyReferenceOperation { Property.Name: "MaxUpdates" } && Of(s.Value) is { } many) { set["extra_updates"] = Text(Math.Max(0, Convert.ToInt64(many) - 1)); done++; continue; } if (f == null || !(shot ? ShotChanges : Changeable).Contains(f)) continue;
			if (s is ICompoundAssignmentOperation c && Of(c.Value) is { } by) v = c.OperatorKind switch { BinaryOperatorKind.Add => $"{{ add = {Text(by)} }}", BinaryOperatorKind.Multiply => $"{{ times = {Text(by)} }}", _ => null };
			else if (s is ISimpleAssignmentOperation p) v = Of(p.Value) is { } to ? Text(to) : Deep(p.Value) is IBinaryOperation { OperatorKind: BinaryOperatorKind.Multiply } x && Field(Deep(x.LeftOperand)) == f && Of(x.RightOperand) is { } times ? $"{{ times = {Text(times)} }}" : null;
			if (v != null) { set[f] = v; done++; }
		}
		if (done == 0) Report.Note(who, "without " + rule.Name);
	}
	static IOperation Deep(IOperation o) { while (o is IConversionOperation or IParenthesizedOperation) o = o is IConversionOperation c ? c.Operand : ((IParenthesizedOperation)o).Operand; return o; }
	/// `if (it.damage < 0) it.damage = 0;`: the game sees to it itself.
	static bool Clamps(IOperation o) { for (var p = o.Parent; p != null; p = p.Parent) if (p is IConditionalOperation { Condition: IBinaryOperation { OperatorKind: BinaryOperatorKind.LessThan } }) return true; return false; }
}
