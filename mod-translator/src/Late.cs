// A look along a line (`Collision.CanHit`) costs far more than any comparison, and mods often ask for it first. Where all that stands beside it only reads, it is asked last:
// the answer is the same, as `a && b` is `b && a` when neither changes nor throws anything. Where that is not sure, all stays as the mod has it.
using System; using System.Collections.Generic; using System.Linq;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	/// What to ask besides in a condition further in, after its own.
	readonly Dictionary<IOperation, (IOperation Instead, string Ask)> besides = new();
	const string LATE = "/* late */ ";

	static bool Sight(IOperation o)
	{
		o = Bare(o); if (o is IUnaryOperation { OperatorKind: UnaryOperatorKind.Not } n) o = Bare(n.Operand);
		return o is IInvocationOperation { TargetMethod: { Name: "CanHit" or "CanHitLine", ContainingType.Name: "Collision", Parameters.Length: 6 } } i && i.Arguments.All(a => Quiet(a.Value));
	}
	static bool Thing1(ITypeSymbol t) => t?.Name is "NPC" or "Projectile" or "Player" && t.ContainingNamespace?.Name == "Terraria";
	/// `Projectile`, `NPC` and `Player` of the class itself.
	static bool Itself(IOperation o) => o is IPropertyReferenceOperation { Property.Name: "Projectile" or "NPC" or "Player", Instance: IInstanceReferenceOperation };
	static readonly HashSet<string> Counting = new() { "Abs", "Sqrt", "Min", "Max", "Distance", "DistanceSquared", "Length", "LengthSquared", "Dot", "DistanceSQ", "WithinRange", "Cos", "Sin" };
	static readonly HashSet<string> Spots = new() { "Center", "Top", "Bottom", "Left", "Right", "TopLeft", "TopRight", "BottomLeft", "BottomRight", "Size" };

	/// It changes nothing and never throws, as long as the things it asks (`Asked`) are there.
	static bool Quiet(IOperation o)
	{
		if (o == null) return false; if (o.ConstantValue.HasValue) return true;
		switch (o)
		{
			case ILocalReferenceOperation { IsDeclaration: false } or IParameterReferenceOperation or IInstanceReferenceOperation { ReferenceKind: InstanceReferenceKind.ContainingTypeInstance }: return true;
			case IParenthesizedOperation p: return Quiet(p.Operand);
			case IConversionOperation c: return c.OperatorMethod == null && !c.IsChecked && c.Type?.IsValueType == true && c.Operand.Type?.IsValueType == true && Quiet(c.Operand);
			case IUnaryOperation u: return !u.IsChecked && (u.OperatorMethod == null || Vector(u.OperatorMethod)) && Quiet(u.Operand);
			case IBinaryOperation b:
				if (b.IsChecked || b.OperatorMethod != null && !Vector(b.OperatorMethod) || b.Type?.IsValueType != true || b.LeftOperand.Type?.IsValueType != true) return false;
				if (b.OperatorKind is BinaryOperatorKind.Divide or BinaryOperatorKind.Remainder && b.Type.SpecialType is not (SpecialType.System_Single or SpecialType.System_Double) && !Vector(b.OperatorMethod) && !(b.RightOperand.ConstantValue is { HasValue: true, Value: not (0 or 0L or null) })) return false;
				return Quiet(b.LeftOperand) && Quiet(b.RightOperand);
			case IFieldReferenceOperation f: return f.Instance == null ? f.Type.IsValueType : (f.Instance is IInstanceReferenceOperation || f.Instance.Type.IsValueType || Thing1(f.Instance.Type)) && f.Type.IsValueType && Quiet(f.Instance);
			case IPropertyReferenceOperation r when Itself(r): return true;
			case IPropertyReferenceOperation r: return Spots.Contains(r.Property.Name) && r.Property.ContainingType.Name == "Entity" && r.Property.ContainingNamespace.Name == "Terraria" && Quiet(r.Instance);
			case IArrayElementReferenceOperation { Indices.Length: 1 } a when Bare(a.ArrayReference) is IFieldReferenceOperation { Field: { ContainingType: { Name: var of } } } list:
				if (of == "Main" && list.Field.Name is "npc" or "projectile" or "player") return Quiet(a.Indices[0]);
				return of is "NPC" or "Projectile" && list.Field.Name is "ai" or "localAI" && a.Indices[0].ConstantValue is { HasValue: true, Value: 0 or 1 or 2 } && Quiet(list.Instance);
			case IInvocationOperation i:
				var at = i.TargetMethod.ContainingType; bool known = Counting.Contains(i.TargetMethod.Name) && (at.Name is "Math" or "MathF" && at.ContainingNamespace.Name == "System" || at.Name == "Vector2" && at.ContainingNamespace.Name == "Framework" || at.Name is "Entity" or "Utils" && at.ContainingNamespace.Name == "Terraria");
				if (i.TargetMethod.Name == "CanBeChasedBy" && at.Name == "NPC") return Quiet(i.Instance) && i.Arguments.All(x => x.Parameter.Ordinal == 0 || Quiet(x.Value)) && i.Arguments.All(x => x.Parameter.Ordinal != 0 || Bare(x.Value) is var who && (who.ConstantValue.HasValue || Quiet(who)));
				return known && (i.Instance == null || Quiet(i.Instance)) && i.Arguments.All(x => Quiet(x.Value));
			default: return false;
		}
		static bool Vector(IMethodSymbol m) => m != null && m.ContainingType.Name == "Vector2" && m.ContainingNamespace.Name == "Framework";
	}
	/// The creatures, shots and players it asks. One of them may not be there, and then it throws: so nothing new is asked before its time.
	static HashSet<string> Asked(IEnumerable<IOperation> all) => all.SelectMany(o => o.DescendantsAndSelf()).Where(o => Thing1(o.Type) && !Itself(o) && o is not (IConversionOperation or IParenthesizedOperation or IInstanceReferenceOperation)).Select(o => o.Syntax.ToString()).ToHashSet();

	static List<IOperation> Terms(IOperation o, params BinaryOperatorKind[] by)
	{
		var all = new List<IOperation>(); void Go(IOperation x) { var b = Bare(x); if (b is IBinaryOperation { OperatorMethod: null } two && by.Contains(two.OperatorKind) && two.Type?.SpecialType == SpecialType.System_Boolean) { Go(two.LeftOperand); Go(two.RightOperand); } else all.Add(b); } Go(o); return all;
	}
	/// Those that come first, and the looks along a line; null when their order must stay. `then`: what is asked behind all of them.
	static (List<IOperation> First, List<IOperation> Sights)? Sorted(List<IOperation> terms, IEnumerable<IOperation> then)
	{
		int n = terms.FindIndex(Sight); if (n < 0 || terms.Any(t => t.Type?.SpecialType != SpecialType.System_Boolean)) return null;
		var before = terms.Take(n).ToList(); var rest = terms.Skip(n).ToList(); var sights = rest.Where(Sight).ToList(); var after = rest.Where(t => !Sight(t)).Concat(then).ToList();
		if (after.Count == 0 || !after.All(Quiet)) return null;
		var there = Asked(before.Concat(sights.Take(1))); if (!Asked(after).IsSubsetOf(there) || !Asked(sights).IsSubsetOf(Asked(before.Concat(after)))) return null;
		return (before.Concat(rest.Where(t => !Sight(t))).ToList(), sights);
	}
	string Late(IBinaryOperation b)
	{
		if (Sorted(Terms(b, b.OperatorKind), Enumerable.Empty<IOperation>()) is not { } s) return null;
		return "(" + LATE + string.Join(b.OperatorKind == BinaryOperatorKind.ConditionalAnd ? " && " : " || ", s.First.Concat(s.Sights).Select(E)) + ")";
	}
	/// An `if` with a line in it around another `if`, and one that only says whether the line is free.
	string Later(IConditionalOperation c)
	{
		if (c.Type != null) return null;
		if (besides.TryGetValue(c, out var more))
		{
			// `if (near & seen)`: what `seen` stands for, or one more question behind its own.
			var own = Terms(c.Condition, BinaryOperatorKind.ConditionalAnd, BinaryOperatorKind.And).Where(t => t != more.Instead).Select(E).Append(more.Ask);
			return $"if {LATE}{string.Join(" && ", own)} {Block(c.WhenTrue)}{(c.WhenFalse != null ? " else " + Block(c.WhenFalse) : "")}\n";
		}
		if (c.WhenFalse != null) return null;
		var body = c.WhenTrue is IBlockOperation k ? k.Operations.ToList() : new List<IOperation> { c.WhenTrue };
		// bool seen = true; if (P) seen = CanHit(…); if (near & seen) …
		if (body.Count == 1 && body[0] is IExpressionStatementOperation { Operation: ISimpleAssignmentOperation { Target: ILocalReferenceOperation { Local: var seen } } sets } && Sight(sets.Value) && Quiet(c.Condition) && c.Parent is IBlockOperation all)
		{
			int n = all.Operations.IndexOf(c); if (n < 1 || n + 1 >= all.Operations.Length) return null;
			if (all.Operations[n - 1] is not IVariableDeclarationGroupOperation made || made.Declarations.SelectMany(d => d.Declarators).ToList() is not { Count: 1 } one || !SymbolEqualityComparer.Default.Equals(one[0].Symbol, seen) || (one[0].Initializer ?? made.Declarations[0].Initializer)?.Value.ConstantValue is not { HasValue: true, Value: true }) return null;
			if (all.Operations[n + 1] is not IConditionalOperation { Type: null } asks || besides.ContainsKey(asks)) return null;
			var terms = Terms(asks.Condition, BinaryOperatorKind.ConditionalAnd, BinaryOperatorKind.And); var its = terms.Where(t => t is ILocalReferenceOperation l && SymbolEqualityComparer.Default.Equals(l.Local, seen)).ToList(); var others = terms.Except(its).ToList();
			IOperation root = c; while (root.Parent != null) root = root.Parent; if (its.Count != 1 || others.Count == 0 || root.Descendants().Count(d => d is ILocalReferenceOperation l && SymbolEqualityComparer.Default.Equals(l.Local, seen)) != 2) return null;
			if (!others.All(Quiet) || !Asked(new[] { sets.Value }).IsSubsetOf(Asked(others))) return null;
			string ask = $"(!({E(c.Condition)}) || {E(sets.Value)})"; besides[asks] = (its[0], ask); return "";
		}
		// if (A && CanHit(…)) { float d = …; if (d < most) { … } }
		var parts = Terms(c.Condition, BinaryOperatorKind.ConditionalAnd); if (body.Count == 0 || body[^1] is not IConditionalOperation { Type: null, WhenFalse: null } inner || besides.ContainsKey(inner)) return null;
		var values = new List<IOperation>(); foreach (var x in body.SkipLast(1)) { if (x is not IVariableDeclarationGroupOperation g) return null; foreach (var d in g.Declarations.SelectMany(d => d.Declarators)) { if (d.Initializer == null) return null; values.Add(d.Initializer.Value); } }
		if (Sorted(parts, values.Append(inner.Condition)) is not { } s || s.Sights.Count != 1) return null;
		string line = E(s.Sights[0]), test = s.First.Count == 0 ? "true" : string.Join(" && ", s.First.Select(E)); besides[inner] = (null, line);
		return $"if {test} {Block(c.WhenTrue)}\n";
	}
}
