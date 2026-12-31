// What is made gets the first values of its own variables, its `SetDefaults` and its `OnSpawn` while it is made; whoever made it writes into it after that.
// The game asks a mod for a shot or a creature only at its first tick, so whoever reaches a new one before does it here.
using System.Collections.Generic; using System.Linq; using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	/// How it starting, in a function with `p`; and those that somebody reaches.
	readonly Dictionary<INamedTypeSymbol, string> starting = new(SymbolEqualityComparer.Default); readonly HashSet<INamedTypeSymbol> young = new(SymbolEqualityComparer.Default);
	/// Its own variables begin: which ones the code uses is known only at the end, so a mark stands there until then.
	readonly HashSet<INamedTypeSymbol> firsts = new(SymbolEqualityComparer.Default);
	string Firsts(INamedTypeSymbol t) { firsts.Add(t); return $"/*{Snake(t.Name)} begins*/"; }
	string Filled(INamedTypeSymbol t) => string.Concat(fields.Where(f => !f.Key.IsStatic && Derives(t, f.Key.ContainingType)).Select(f => Begin(f.Value, "p")));
	static bool Keeps(INamedTypeSymbol t) { for (; t != null && t.DeclaringSyntaxReferences.Length > 0; t = t.BaseType) if (t.GetMembers().OfType<IFieldSymbol>().Any(f => !f.IsStatic && !f.IsConst)) return true; return false; }
	/// It, seen as one of the kind `t`; `made`: it was made just now.
	string Young(ITypeSymbol t, string it, bool made = false)
	{
		if (Meant(t) is not INamedTypeSymbol { IsAbstract: false } n || !(Kind(n) is "ModProjectile" or "ModNPC" ? Names.ContainsKey(n) : Kind(n) is "GlobalProjectile" or "GlobalNPC" && PerEntity(n))) return it;
		young.Add(n); return $"{(made ? "made_" : "young_")}{Snake(n.Name)}({it})";
	}
	/// The `T` of `ModContent.ProjectileType<T>()`.
	static ITypeSymbol KindOf(IOperation o) => Bare(o) is IInvocationOperation { TargetMethod: { Name: "ProjectileType" or "NPCType", TypeArguments: { Length: 1 } t } } ? t[0] : null;
	/// The functions for all that were asked for.
	IEnumerable<string> Youngs()
	{
		foreach (var t in young.OrderBy(t => t.Name, System.StringComparer.Ordinal))
		{
			string k = Kind(t), n = Snake(t.Name), seen = "SEEN_" + n.ToUpperInvariant(), of = k.EndsWith("NPC") ? "npc" : "projectile", w = of == "npc" ? "Npc" : "Projectile"; bool has = starting.TryGetValue(t, out string begin) && begin != "";
			string one = k.StartsWith("Mod") ? $" && e.whole({of}::KIND) == {Number(of.ToUpperInvariant(), Key(t))}" : "";
			yield return $"fn young_{n}(e: {w}) -> {w} {{\n" + (has ? $"if {seen}.due(e.0) && e.is({of}::ACTIVE){one} {{ let p = e.0; {begin.TrimEnd().Replace(Firsts(t), Filled(t))} }}\n" : "") + "e\n}\n" + $"fn made_{n}(e: {w}) -> {w} {{\n" + (has ? seen + ".gone(e.0); " : "") + $"young_{n}(e)\n}}\n";
		}
	}
}
