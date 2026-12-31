// A mod's program as a whole, for `rt/src/whole.rs`: its library is not turned into Rust but its steps are made ready (every type and every place known, one
// method for each kind it is used with). What it asks from outside comes from `kit/`, our own writing: a class of the kit stands for the one of the same name,
// `[Is("Name")]` for one of .NET, and `[Has("Name")]` has methods for one. What little is left of .NET (`KeyValuePair`, `T?`) is taken from its own library.
using System; using System.Collections.Generic; using System.Collections.Immutable; using System.IO; using System.Linq; using System.Reflection.Metadata; using System.Reflection.Metadata.Ecma335; using System.Text;
using ICSharpCode.Decompiler.Disassembler; using ICSharpCode.Decompiler.Metadata; using ICSharpCode.Decompiler.TypeSystem; using ICSharpCode.Decompiler.TypeSystem.Implementation;

partial class Whole
{
	enum Op { NOP, LD, LDN, ST, STN, LDA, C32, C64, STR, DUP, POP, BIN, CMP, NEG, NOT, CONV, BR, BRT, BRF, SWITCH, CALL, RET, VCALL, NATIVE, NEWOBJ, NEWVAL, LDF, STF, ADDA, PICK, LDS, STS, LDSA, INIT, NEWARR, LDLEN,
		LDELEM, STELEM, LDELEMA, ISINST, CAST, BOX, BOXN, UNBOXN, ZERO, LDVF, NEWDEL, DELINV, THROW, RETHROW, LEAVE, ENDFIN, MISS, ARRDATA, CATCH, DEREF, BOXAT, FILTER }
	class NotKnown : Exception { public NotKnown(string s) : base(s) { } }

	readonly SimpleCompilation c; readonly IModule mod, kit; /* Libraries of mods it needs, whose classes the kit does not stand for: their steps go into the program too. */ readonly HashSet<IModule> with = new(); readonly Dictionary<string, ITypeDefinition> stands = new(), helps = new(); readonly Mapper map;
	/// What it needs and nobody has, and who asks for it.
	public readonly SortedDictionary<string, SortedSet<string>> Missing = new(StringComparer.Ordinal); public readonly SortedSet<string> Foreign = new(StringComparer.Ordinal); public int Methods => methods.Count(m => m.Of.ParentModule == mod); public readonly List<string> Kinds = new(); /* `GlobalNPC.PreAI`: what of the kit's the mod does itself. */ public readonly HashSet<string> Does = new();

	class Mapper : TypeVisitor
	{
		readonly Dictionary<string, ITypeDefinition> to; public Mapper(Dictionary<string, ITypeDefinition> t) => to = t;
		public override IType VisitTypeDefinition(ITypeDefinition t) => to.TryGetValue(t.ReflectionName, out var s) ? s : t;
		// A list with two directions is one of ours.
		public override IType VisitArrayType(ArrayType t) => t.Dimensions == 2 && to.TryGetValue("Core.Grid`1", out var g) ? new ParameterizedType(g, new[] { t.ElementType.AcceptVisitor(this) }) : base.VisitArrayType(t);
		public override IType VisitOtherType(IType t) => t.Kind == TypeKind.Unknown && to.TryGetValue(t.ReflectionName, out var s) ? s : base.VisitOtherType(t);
	}
	IType Map(IType t) => t.AcceptVisitor(map);
	static string Name(IType t) => t.ReflectionName;

	public Whole(string library, string kitFile, IEnumerable<string> folders)
	{
		var needs = new HashSet<MetadataFile>(); string beside = Path.Combine(Path.GetDirectoryName(Path.GetFullPath(library)), "needs"); var find = new UniversalAssemblyResolver(library, false, ".NETCoreApp,Version=v8.0"); foreach (string d in folders) find.AddSearchDirectory(d); if (Directory.Exists(beside)) foreach (string d in Directory.EnumerateDirectories(beside, "*", SearchOption.AllDirectories)) find.AddSearchDirectory(d); if (Directory.Exists(beside)) find.AddSearchDirectory(beside);
		const TypeSystemOptions how = TypeSystemOptions.None; var all = new Dictionary<string, MetadataFile>(); var order = new List<MetadataFile>(); var main = new PEFile(library); var own = new PEFile(kitFile); var fx = Path.GetDirectoryName(typeof(object).Assembly.Location);
		void Go(MetadataFile f) { if (!all.TryAdd(f.Name, f)) return; order.Add(f); if (Path.GetFullPath(f.FileName).StartsWith(beside + "/")) needs.Add(f); else if (f != main && f != own && Path.GetDirectoryName(f.FileName) != fx) return; foreach (var r in f.AssemblyReferences) if (!all.ContainsKey(r.Name)) { string there = Path.Combine(fx, r.Name + ".dll"); var g = File.Exists(there) ? new PEFile(there) : find.Resolve(r); if (g != null) Go(g); } }
		Go(main); Go(own); c = new SimpleCompilation(main.WithOptions(how), order.Skip(1).Select(f => f.WithOptions(how))); mod = c.MainModule; kit = c.Modules.First(m => m.AssemblyName == own.Name);
		foreach (var t in kit.TypeDefinitions)
		{
			var marks = t.GetAttributes().Where(a => a.AttributeType.Name is "IsAttribute" or "HasAttribute").ToList(); foreach (var a in marks) (a.AttributeType.Name == "IsAttribute" ? stands : helps)[(string)a.FixedArguments[0].Value] = t; if (marks.Count == 0) stands[t.ReflectionName] = t;
		}
		map = new Mapper(stands); foreach (var f in needs) if (c.Modules.FirstOrDefault(m => m.AssemblyName == f.Name) is { } l && !l.TypeDefinitions.Any(t => t.Accessibility == Accessibility.Public && stands.ContainsKey(t.ReflectionName) && t.Namespace != "")) with.Add(l);
	}

	// ---- Types

	class T { public int Id = -1, Size, Set; public IType Of; public bool Value; public List<int> Refs = new(); public Dictionary<string, (int At, IType Type)> Fields = new(); public int Init; public IType Elem; }
	readonly Dictionary<string, T> infos = new(); readonly List<T> types = new();
	static readonly HashSet<KnownTypeCode> Plain = new() { KnownTypeCode.Boolean, KnownTypeCode.Char, KnownTypeCode.SByte, KnownTypeCode.Byte, KnownTypeCode.Int16, KnownTypeCode.UInt16, KnownTypeCode.Int32, KnownTypeCode.UInt32, KnownTypeCode.Int64, KnownTypeCode.UInt64, KnownTypeCode.IntPtr, KnownTypeCode.UIntPtr, KnownTypeCode.Single, KnownTypeCode.Double };
	static KnownTypeCode Code(IType t) => t.GetDefinition()?.KnownTypeCode ?? KnownTypeCode.None;
	/// i, l, f, d: numbers; o: an object or a place; s: a structure.
	static char K(IType t)
	{
		if (t.Kind == TypeKind.Enum) return K(t.GetDefinition().EnumUnderlyingType); var k = Code(t);
		return k switch { KnownTypeCode.Single => 'f', KnownTypeCode.Double => 'd', KnownTypeCode.Int64 or KnownTypeCode.UInt64 or KnownTypeCode.IntPtr or KnownTypeCode.UIntPtr => 'l', _ => t.Kind is TypeKind.NInt or TypeKind.NUInt ? 'l' : Plain.Contains(k) ? 'i' : t.Kind == TypeKind.Struct ? 's' : 'o' };
	}
	static bool IsRef(IType t) => K(t) == 'o' && t.Kind is not (TypeKind.ByReference or TypeKind.Pointer);
	static bool IsValue(IType t) => K(t) != 'o';
	int Slots(IType t) => t.Kind == TypeKind.Void ? 0 : K(t) == 's' ? Info(t).Size : 1;
	static IField[] Own(ITypeDefinition d) => d.Fields.Where(f => !f.IsStatic && !f.IsConst).ToArray();
	T Info(IType raw)
	{
		var t = Map(raw); string n = Name(t); if (infos.TryGetValue(n, out var i)) return i; infos[n] = i = new T { Of = t, Value = IsValue(t) };
		if (t is ArrayType a) { if (a.Dimensions != 1) throw new NotKnown("a list with several directions"); i.Elem = Map(a.ElementType); i.Size = Slots(i.Elem); i.Refs = RefsOf(i.Elem); return i; }
		if (K(t) is not ('o' or 's') || t.Kind == TypeKind.Enum) { i.Size = 1; return i; } var d = t.GetDefinition(); if (d == null) { if (t.Kind == TypeKind.Unknown) i.Size = 1; return i; } if (t.Kind == TypeKind.Delegate) { i.Size = 2; return i; }
		// What it builds on first.
		if (!i.Value && Base(t) is { } b && Name(b) != "System.Object") { var up = Info(b); i.Size = up.Size; i.Refs.AddRange(up.Refs); foreach (var f in up.Fields) i.Fields[f.Key] = f.Value; }
		var sub = t.GetSubstitution(); foreach (var f in Own(d)) { var ft = Map(f.Type.AcceptVisitor(sub)); if (!i.Value || K(ft) != 's' || Name(ft) != n) { i.Fields[Name(d) + "::" + f.Name] = (i.Size, ft); i.Refs.AddRange(RefsOf(ft).Select(r => r + i.Size)); i.Size += Slots(ft); } }
		if (i.Value) i.Size = Math.Max(1, i.Size); return i;
	}
	List<int> RefsOf(IType t) => K(t) == 's' ? Info(t).Refs : IsRef(t) ? new List<int> { 0 } : new List<int>();
	/// One that objects are made of.
	T Made(IType t) { var i = Info(t); if (i.Id < 0) { i.Id = types.Count; types.Add(i); if (IsRef(i.Of) || i.Value) again = true; Init(i); } return i; }
	/// Its static constructor.
	T Init(T i)
	{
		if (i.Set == 0) { i.Set = 1; if (i.Of.GetDefinition() is { } d && Mine(d) && d.Methods.FirstOrDefault(m => m.IsStatic && m.Name == ".cctor") is { } s) { if (i.Id < 0) { i.Id = types.Count; types.Add(i); } i.Init = Get(s.Specialize(new TypeParameterSubstitution(i.Of.TypeArguments, null))).Id + 1; } } return i;
	}
	bool Mine(ITypeDefinition d) => d.ParentModule == mod || d.ParentModule == kit || with.Contains(d.ParentModule);
	IType Base(IType t) { t = Map(t); if (t is ArrayType) return c.FindType(KnownTypeCode.Array); var d = t.GetDefinition(); if (d == null || d.Kind == TypeKind.Interface) return null; var b = t.DirectBaseTypes.FirstOrDefault(x => x.Kind != TypeKind.Interface); return b == null ? null : Map(b); }
	IEnumerable<IType> Chain(IType t) { for (t = Map(t); t != null; t = Base(t)) yield return t; }
	readonly Dictionary<string, HashSet<string>> above = new(); readonly Dictionary<string, List<IType>> faces = new();
	/// All it is, itself too.
	List<IType> All(IType t)
	{
		t = Map(t); if (faces.TryGetValue(Name(t), out var l)) return l; var seen = new HashSet<string>(); l = new(); void Go(IType x) { x = Map(x); if (!seen.Add(Name(x))) return; l.Add(x); foreach (var b in x.DirectBaseTypes) Go(b); if (x is ArrayType) Go(c.FindType(KnownTypeCode.Array)); }
		Go(t); return faces[Name(t)] = l;
	}
	/// `from` can be taken for `to`; a list of texts for one of objects too.
	bool Fits(IType from, IType to)
	{
		string n = Name(to); if (n == "System.Object") return true; foreach (var x in All(from)) { if (Name(x) == n) return true; if (x is ParameterizedType p && to is ParameterizedType q && Same(p.GetDefinition(), q.GetDefinition()) && p.TypeArguments.Zip(q.TypeArguments, p.GetDefinition().TypeParameters).All(z => Name(z.First) == Name(z.Second) || z.Third.Variance == VarianceModifier.Covariant && IsRef(z.First) && Fits(z.First, z.Second) || z.Third.Variance == VarianceModifier.Contravariant && IsRef(z.First) && Fits(z.Second, z.First))) return true; }
		return from is ArrayType a && to is ArrayType b && IsRef(a.ElementType) && IsRef(b.ElementType) && Fits(a.ElementType, b.ElementType);
	}
	static bool Same(ITypeDefinition a, ITypeDefinition b) => a != null && b != null && a.ReflectionName == b.ReflectionName;

	// ---- Methods

	class M { public int Id, Args, Locals, Back, Most; public bool Alone; public string Key; public IMethod Of; public List<uint> Code = new(); public List<uint[]> Eh = new(); /* Places a `ref` can lead to; what a step gives back, or how much follows it, where the step itself does not say. */ public HashSet<int> Shown = new(); public Dictionary<int, int> Gives = new(); }
	readonly Dictionary<string, M> byKey = new(); readonly List<M> methods = new(); readonly Queue<M> open = new(); readonly List<string> natives = new(), texts = new(), missing = new();
	static int Index(List<string> l, string s) { int i = l.IndexOf(s); if (i < 0) { i = l.Count; l.Add(s); } return i; }
	readonly Dictionary<ITypeDefinition, List<IMethod>> having = new();
	List<IMethod> Has(ITypeDefinition d) { if (having.TryGetValue(d, out var l)) return l; l = d.Methods.ToList(); foreach (var p in d.Properties) { if (p.Getter != null) l.Add(p.Getter); if (p.Setter != null) l.Add(p.Setter); } foreach (var e in d.Events) { if (e.AddAccessor != null) l.Add(e.AddAccessor); if (e.RemoveAccessor != null) l.Add(e.RemoveAccessor); } return having[d] = l; }
	string Sign(IEnumerable<IType> t) => string.Join(",", t.Select(x => Name(Map(x))));
	string Key(IMethod m) => Name(Map(m.DeclaringType)) + "::" + m.Name + (m.TypeArguments.Count > 0 ? "<" + Sign(m.TypeArguments) + ">" : "") + "(" + Sign(m.Parameters.Select(p => p.Type)) + ")" + (m.Name.StartsWith("op_") ? Name(Map(m.ReturnType)) : "");
	IMethod With(IMethod def, IType owner, IEnumerable<IType> args) => def.Specialize(new TypeParameterSubstitution(owner.TypeArguments.ToArray(), args.Select(Map).ToArray()));
	/// The one of a class that has the same name and is given the same. `self`: as a static one that is given the object first.
	IMethod Pick(ITypeDefinition d, IType owner, IMethod m, bool self, string name = null)
	{
		name ??= m.Name; int n = m.Parameters.Count + (self ? 1 : 0); var args = m.TypeArguments; var all = Has(d).Where(x => x.Name == name && x.Parameters.Count == n && x.TypeParameters.Count == args.Count && (self ? x.IsStatic : x.IsStatic == m.IsStatic)).Select(x => With(x, owner, args)).ToList();
		string sign = Sign(m.Parameters.Select(p => p.Type)), back = Name(Map(m.ReturnType)); var good = all.Where(x => Sign(x.Parameters.Skip(self ? 1 : 0).Select(p => p.Type)) == sign && (!name.StartsWith("op_") || Name(Map(x.ReturnType)) == back)).ToList(); return good.Count > 0 ? good[0] : all.Count == 1 && !self ? all[0] : null;
	}
	/// Methods for a class of .NET stand in the kit as static ones.
	IMethod Help(IType t, IMethod m)
	{
		string n = t is ArrayType ? "[]" : t.GetDefinition()?.ReflectionName; if (n == null || !helps.TryGetValue(n, out var h)) return null; if (t is ArrayType a) return Has(h).Where(x => x.Name == m.Name && x.Parameters.Count == m.Parameters.Count + 1 && x.TypeParameters.Count == 1).Select(x => With(x, h, new[] { a.ElementType })).FirstOrDefault();
		if (m.IsConstructor) return Has(h).Where(x => x.Name == "New" && x.Parameters.Count == m.Parameters.Count).Select(x => With(x, h, Array.Empty<IType>())).FirstOrDefault(x => Sign(x.Parameters.Select(p => p.Type)) == Sign(m.Parameters.Select(p => p.Type)));
		return m.IsStatic ? Pick(h, h, m, false) : Pick(h, h, m, true);
	}
	/// What is really called.
	IMethod Find(IMethod m)
	{
		var owner = Map(m.DeclaringType); if (Help(owner, m) is { } help) return help; var d = owner.GetDefinition(); if (d == null) return null;
		if (m.MemberDefinition is IMethod own && own.DeclaringTypeDefinition == d) return With(own, owner, m.TypeArguments);
		for (var t = owner; t != null; t = m.IsConstructor ? null : Base(t)) if (t.GetDefinition() is { } x && Pick(x, t, m, false) is { } found) return found; return null;
	}
	M Get(IMethod m)
	{
		string k = Key(m); if (byKey.TryGetValue(k, out var g)) return g; g = new M { Id = methods.Count, Key = k, Of = m, Alone = m.IsStatic, Back = Slots(Map(m.ReturnType)), Args = (m.IsStatic ? 0 : 1) + m.Parameters.Sum(p => Slots(Map(p.Type))) }; byKey[k] = g; methods.Add(g); open.Enqueue(g); return g;
	}
	// Of the types that are read from a file (`Deserialize<T>`, marked `[Reads]` in the kit): what they are, what they are of, their variables, and how one is made.
	class Shape { public int Id, Kind, Ctor; public int[] Of = { -1, -1 }; public List<(string Name, int Type, int At)> Fields = new(); }
	readonly Dictionary<string, Shape> forms = new();
	/// -1: this is not known, and what a file has for it is left out.
	int Form(IType raw)
	{
		var t = Map(raw); string n = Name(t); if (forms.TryGetValue(n, out var f)) return f.Id; int kind = Code(t) switch { KnownTypeCode.String => 1, KnownTypeCode.Int32 => 2, KnownTypeCode.Single => 3, KnownTypeCode.Double => 4, KnownTypeCode.Boolean => 5, KnownTypeCode.Int64 => 9, _ => t is ArrayType ? 8 : -1 };
		var d = t.GetDefinition(); if (kind < 0 && d != null) kind = d.ReflectionName == "System.Collections.Generic.List`1" || stands.GetValueOrDefault("System.Collections.Generic.List`1") == d ? 6 : stands.GetValueOrDefault("System.Collections.Generic.Dictionary`2") == d ? 7 : d.Kind == TypeKind.Class && d.ParentModule == mod ? 0 : d.ParentModule == kit && d.Namespace == "Terraria.ModLoader.Config" && d.Name.EndsWith("Definition") ? 10 : -1; if (kind < 0) return -1;
		var i = Made(t); forms[n] = f = new Shape { Id = i.Id, Kind = kind }; if (kind is 0 or 6 or 7 && d.Methods.FirstOrDefault(m => m.IsConstructor && !m.IsStatic && m.Parameters.Count == 0) is { } c1) f.Ctor = Get(c1.Specialize(new TypeParameterSubstitution(t.TypeArguments, null))).Id + 1;
		if (t is ArrayType a) f.Of[0] = Form(a.ElementType); else if (kind is 6 or 7) for (int k = 0; k < t.TypeArguments.Count; k++) f.Of[k] = Form(t.TypeArguments[k]); else if (kind == 0) foreach (var x in i.Fields) { string name = x.Key[(x.Key.IndexOf("::") + 2)..]; if (name.StartsWith("<")) name = name[1..name.IndexOf('>')]; f.Fields.Add((name, Form(x.Value.Type), x.Value.At)); }
		// What is no variable but two methods: `<` gives it, `>` takes it.
		if (kind == 0) foreach (var p in d.Properties.Where(p => !p.IsStatic && p.CanGet && p.CanSet && p.Getter.Accessibility == Accessibility.Public && p.Setter.Accessibility == Accessibility.Public && p.Parameters.Count == 0 && !d.Fields.Any(x => x.Name == "<" + p.Name + ">k__BackingField"))) { int of = Form(p.ReturnType); f.Fields.Add(("<" + p.Name, of, -2 - Get(p.Getter).Id)); f.Fields.Add((">" + p.Name, of, -2 - Get(p.Setter).Id)); }
		return f.Id;
	}
	bool Native(IMethod m) => !m.HasBody && m.ParentModule == kit && m.IsStatic;

	// Which body an object has for a method is known when all types are: a list for each method that is asked so.
	class Send { public int Id; public IMethod Of; public Dictionary<int, int> To = new(); }
	readonly Dictionary<string, Send> sends = new(); bool again;
	Send Asked(IMethod m) { string k = Key(m); if (!sends.TryGetValue(k, out var s)) { sends[k] = s = new Send { Id = sends.Count, Of = m }; again = true; } return s; }
	readonly Dictionary<string, (int Id, IType To)> casts = new(); int CastTo(IType t) { t = Map(t); if (!casts.TryGetValue(Name(t), out var s)) casts[Name(t)] = s = (casts.Count, t); return s.Id; }
	/// One that gives back something narrower than the one it stands for: a new place for the compiler, and still the same method.
	static bool Narrower(IMethod x) => x.IsVirtual && !x.IsStatic && x.GetAttributes().Any(a => a.AttributeType.Name == "PreserveBaseOverridesAttribute");
	/// The body `t` has for `m`, or null.
	IMethod Impl(IType t, IMethod m)
	{
		if (Map(t).Kind == TypeKind.Interface) return null; 		var owner = Map(m.DeclaringType); string sign = Sign(m.Parameters.Select(p => p.Type)); bool Fit(IMethod x) => x.Parameters.Count == m.Parameters.Count && x.TypeParameters.Count == m.TypeArguments.Count && Sign(x.Parameters.Select(p => p.Type)) == sign;
		if (owner.Kind == TypeKind.Interface)
		{
			foreach (var c1 in Chain(t))
			{
				if (Help(c1, m) is { } h) return h; if (c1.GetDefinition() is not { } d) continue; foreach (var x in Has(d).Where(x => !x.IsStatic && x.IsExplicitInterfaceImplementation && x.Name.EndsWith("." + m.Name))) { var y = With(x, c1, m.TypeArguments); if (y.ExplicitlyImplementedInterfaceMembers.Any(i => i.Name == m.Name && Same(Map(i.DeclaringType).GetDefinition(), owner.GetDefinition()) && (Name(Map(i.DeclaringType)) == Name(owner) || Has(d).Count(z => z.Name == x.Name) == 1)) && y.Parameters.Count == m.Parameters.Count) return y; }
				foreach (var x in Has(d).Where(x => !x.IsStatic && x.Name == m.Name && x.TypeParameters.Count == m.TypeArguments.Count && x.Parameters.Count == m.Parameters.Count)) { var y = With(x, c1, m.TypeArguments); /* `Step GetEnumerator()` of a list is not what `IEnumerable<T>` asks for. */ if (IsValue(Map(y.ReturnType)) && Map(m.ReturnType).Kind == TypeKind.Interface) continue; if (Fit(y)) return x.IsAbstract || x.IsVirtual || x.IsOverride ? Impl(t, y) : y; }
			}
			// What compares any objects is asked to compare two of one kind.
			if (owner is ParameterizedType) foreach (var x in All(t)) if (x is ParameterizedType p && Same(p.GetDefinition(), owner.GetDefinition()) && Name(p) != Name(owner) && Fits(p, owner) && Impl(t, With((IMethod)m.MemberDefinition, p, m.TypeArguments)) is { } wide) return wide;
			return m.HasBody ? m : null;
		}
		foreach (var c1 in Chain(t))
		{
			if (Help(c1, m) is { } h) return h; if (c1.GetDefinition() is not { } d) continue; if (Same(d, owner.GetDefinition())) return m.IsAbstract ? null : m;
			foreach (var x in Has(d).Where(x => (x.IsOverride || Narrower(x)) && x.Name == m.Name && x.Parameters.Count == m.Parameters.Count)) { var y = With(x, c1, m.TypeArguments); if (Fit(y)) return y.IsAbstract ? null : y; }
		}
		return null;
	}

	/// What of the mod is there and nobody calls it.
	public readonly SortedSet<string> Never = new(StringComparer.Ordinal);
	/// `makes`: marked in the kit with `[Made]`; `settings`: a class, its variable, its name, its kind (0 a number with parts, 1 a whole one, 2 yes or no, 3 a number with twice as many places).
	public byte[] Build(Func<string, string> inner, IEnumerable<(string Class, string Field, string Name, int Kind)> settings)
	{
		var host = kit.TypeDefinitions.First(t => t.ReflectionName == "Host"); var enters = Has(host).Where(m => m.IsStatic && m.Accessibility == Accessibility.Public && !m.IsConstructor).Select(m => (m.Name, Get(m))).ToList(); var text = Made(c.FindType(KnownTypeCode.String)); var wrong = Made(kit.TypeDefinitions.First(t => t.ReflectionName == "Core.Error")); Made(kit.TypeDefinitions.First(t => t.ReflectionName == "Core.Kind")); Made(new ArrayType(c, c.FindType(KnownTypeCode.Byte)));
		var makes = new List<(T, M, string)>(); bool Marked(ITypeDefinition t, string a) => t.GetAttributes().Any(x => x.AttributeType.Name == a);
		// Those of a library run in this program too: it has them for itself.
		foreach (var t in with.Append(mod).Distinct().SelectMany(m => m.TypeDefinitions).Where(t => t.Kind == TypeKind.Class && !t.IsAbstract && !t.IsStatic && t.TypeParameterCount == 0).OrderBy(t => t.ReflectionName, StringComparer.Ordinal))
		{
			var of = Chain(t).Select(x => x.GetDefinition()).FirstOrDefault(d => d != null && d.ParentModule == kit && Marked(d, "MadeAttribute")); if (Marked(t, "AutoloadAttribute") && t.GetAttributes().First(x => x.AttributeType.Name == "AutoloadAttribute").FixedArguments is { Length: > 0 } auto && auto[0].Value is false) continue;
			// What the game loads and has no list for: the mod's own kinds of things.
			of ??= All(t).Select(x => x.GetDefinition()).FirstOrDefault(d => d != null && d.Name == "ILoadable" && d.ParentModule == kit); if (of == null) continue; if (of.Name == "ILoadable")
			{
				// An NPC or a shot has gone into the port's own lists; one that rewrites the game's steps finds none to rewrite.
				if (Chain(t).Any(x => x.Name is "ModNPC" or "ModProjectile" or "ModBuff" or "ModPrefix" or "ModWall")) continue; if (Chain(t).Any(x => x.Name == "TagSerializer")) continue; if (Chain(t).FirstOrDefault(x => x.Name is "ModCommand" or "ModMapLayer" or "ModPylon" or "PreJITFilter") is { } none) { Missing[none.Name + ": " + t.Name] = new(StringComparer.Ordinal) { t.Name }; continue; } if (Chain(t).Any(x => x.FullName == "SerousCommonLib.API.Edit")) { Missing["what it changes in the game's own code: " + t.Name] = new(StringComparer.Ordinal) { t.Name }; continue; }
			}
			 if (of.GetAttributes().FirstOrDefault(x => x.AttributeType.Name == "MadeAttribute")?.FixedArguments is { Length: > 0 } only && only[0].Value is string need && !Marked(t, need)) continue;
			foreach (var m in t.Methods.Where(m => m.IsOverride && !m.IsAccessor))
			{
				// A method the mod itself began is called by the mod itself.
				if (Chain(t).Skip(1).Any(x => x.GetDefinition() is { } b && (b.ParentModule == mod || with.Contains(b.ParentModule)) && b.Methods.Any(y => y.Name == m.Name && (y.IsVirtual || y.IsAbstract) && !y.IsOverride))) continue;
				Does.Add(of.Name + "." + m.Name); var known = Chain(t).Select(x => x.GetDefinition()).Where(d => d != null && d.ParentModule == kit).SelectMany(d => d.Methods).Where(x => x.Name == m.Name).ToList(); if (known.Count == 0) { string what = of.Name + "." + m.Name; if (!Missing.TryGetValue(what, out var by)) Missing[what] = by = new(StringComparer.Ordinal); by.Add(t.Name); }
				else if (known.Any(x => x.GetAttributes().Any(a => a.AttributeType.Name == "NeverAttribute"))) Never.Add(t.Name + "." + m.Name);
			}
			if (t.Methods.FirstOrDefault(m => m.IsConstructor && !m.IsStatic && m.Parameters.Count == 0) is { } ctor) { makes.Add((Made(t), Get(ctor), (of.Name == "Mod" && t.ParentModule != mod ? "Library" : of.Name) + ":" + (Rank(t, of) ?? inner(t.Name)))); Kinds.Add(of.Name); }
		}
		// `[RegisterUI(layer, priority)]`: which window lies over which.
		string Rank(ITypeDefinition t, ITypeDefinition of) => of.Name == "BaseBody" ? (t.GetAttributes().FirstOrDefault(a => a.AttributeType.Name == "RegisterUIAttribute")?.FixedArguments.Select(a => a.Value).OfType<int>().FirstOrDefault() ?? 0).ToString() : null;
		makes = makes.OrderBy(m => m.Item3.StartsWith("Mod:") ? 0 : m.Item3.StartsWith("ModConfig:") ? 1 : 2).ToList();
		// Until nothing new is asked: what can be made says which bodies are needed, and those make more.
		do { again = false; while (open.TryDequeue(out var m)) Compile(m); foreach (var s in sends.Values.ToList()) for (int i = 0; i < types.Count; i++) { var t = types[i]; if (s.To.ContainsKey(i) || t.Of.GetDefinition()?.ReflectionName is "System.DateOnly" or "System.Decimal" || !Fits(t.Of, Map(s.Of.DeclaringType))) continue; if (Impl(t.Of, s.Of) is { } b) s.To[i] = Get(b).Id; else if (!s.Of.IsAbstract) { } } } while (open.Count > 0 || again);
		var o = new MemoryStream(); void N(long v) => o.Write(BitConverter.GetBytes((uint)v)); void S(string s) { var b = Encoding.UTF8.GetBytes(s); N(b.Length); o.Write(b); } void L<X>(ICollection<X> l, Action<X> f) { N(l.Count); foreach (var x in l) f(x); }
		N(0x57535254); L(natives, S); L(texts, S);
		L(types, t => { bool list = t.Of is ArrayType; S(Name(t.Of)); N(t.Size); N((t.Value ? 1 : 0) | (list ? 2 : 0) | (t.Of.Kind == TypeKind.Delegate ? 4 : 0) | (t.Of.GetDefinition() is { } d && Marked(d, "WeakAttribute") ? 8 : 0)); N(t.Init); L(t.Refs, r => N(r)); L(t.Of.Kind == TypeKind.Enum ? t.Of.GetDefinition().Fields.Where(f => f.IsConst).ToList() : new List<IField>(), f => { N((uint)Convert.ToInt64(f.GetConstantValue())); S(f.Name); }); });
		N(statics); L(staticRefs, r => N(r));
		L(methods, m => { S(m.Key.Split('(')[0]); N(m.Args); N(m.Locals); N(m.Back); N(m.Most); N(m.Alone ? 1 : 0); L(m.Code, w => N(w)); L(m.Eh, e => { foreach (uint x in e) N(x); }); });
		L(sends.Values.OrderBy(s => s.Id).ToList(), s => L(s.To.ToList(), p => { N(p.Key); N(p.Value); })); L(casts.Values.OrderBy(s => s.Id).ToList(), s => L(types.Where(t => Fits(t.Of, s.To)).ToList(), t => N(t.Id)));
		L(missing, S); L(makes, m => { N(m.Item1.Id); N(m.Item2.Id); S(m.Item3); });
		var set = settings.Select(s => (s, types.FirstOrDefault(t => Name(t.Of) == s.Class))).Where(s => s.Item2 != null).Select(s => (s.s, s.Item2, s.Item2.Fields.Where(f => f.Key == s.s.Class + "::" + s.s.Field || f.Key == s.s.Class + "::<" + s.s.Field + ">k__BackingField").Select(f => (int?)f.Value.At).FirstOrDefault())).Where(s => s.Item3 != null).ToList(); var own = types.Where(t => t.Of.GetDefinition() is { } d && d.ParentModule == mod && Chain(t.Of).Any(x => x.Name == "ModConfig") && placed.ContainsKey(Name(t.Of) + "::Instance")).ToList(); var first = Firsts(); N(set.Count + first.Count + own.Count); foreach (var t in own) { N(t.Id); N(placed[Name(t.Of) + "::Instance"]); N(5); S(""); } foreach (var s in set) { N(s.Item2.Id); N(s.Item3.Value); N(s.s.Kind); S(s.s.Name); } foreach (var (id, slot, bits) in first) { N(id); N(slot); N(4); S(bits.ToString()); }
		L(enters, e => { S(e.Name); N(e.Item2.Id); }); L(named, x => { N(x.Type); N(x.With); N(x.Method); }); N(text.Id); N(wrong.Id); L(forms.Values, f => { N(f.Id); N(f.Kind); N(f.Of[0]); N(f.Of[1]); N(f.Ctor); L(f.Fields, x => { S(x.Name); N(x.Type); N(x.At); }); }); return o.ToArray();
	}

	/// What `[DefaultValue]` says of the settings the port has no page for: a place on the window, one of several words.
	List<(int, int, long)> Firsts()
	{
		var l = new List<(int, int, long)>(); foreach (var t in types.Where(t => t.Of.GetDefinition() is { } d && d.ParentModule == mod && Chain(t.Of).Any(x => x.Name == "ModConfig")).ToList()) foreach (var m in t.Of.GetDefinition().Members)
		{
			var a = m.GetAttributes().FirstOrDefault(a => a.AttributeType.Name == "DefaultValueAttribute"); if (a == null || m is not IField and not IProperty) continue; string key = Name(t.Of) + "::"; if (!t.Fields.TryGetValue(key + m.Name, out var f) && !t.Fields.TryGetValue(key + "<" + m.Name + ">k__BackingField", out f)) continue;
			long Bits(object v) => v switch { float x => BitConverter.SingleToInt32Bits(x) & 0xffffffffL, double x => BitConverter.DoubleToInt64Bits(x), bool x => x ? 1 : 0, _ => Convert.ToInt64(v) & 0xffffffffL }; var g = a.FixedArguments; if (g.Length == 1 && g[0].Value is { } v and not string) l.Add((t.Id, f.At, Bits(v)));
			else if (g.Length == 2 && g[1].Value is string s && m.ReturnType.Name == "Vector2") { var n = s.Split(','); for (int i = 0; i < 2; i++) l.Add((t.Id, f.At + i, Bits(float.Parse(n[i], System.Globalization.CultureInfo.InvariantCulture)))); }
		}
		return l;
	}

	// ---- Static variables

	/// What can be made by a `Type` and a list of objects: every class a `typeof` of the mod names.
	readonly List<(int Type, int With, int Method)> named = new(); readonly HashSet<string> namedSeen = new();
	void ByName(IType t) { if (t.GetDefinition() is not { Kind: TypeKind.Class, IsAbstract: false } d || d.ParentModule != mod || !namedSeen.Add(Name(t))) return; foreach (var m in t.GetConstructors(m => !m.IsStatic)) if (m.Parameters.All(p => p.Type.IsReferenceType == true)) named.Add((Made(t).Id, m.Parameters.Count, Get(m).Id)); }

	int statics; readonly List<int> staticRefs = new(); readonly Dictionary<string, int> placed = new();
	int Static(string key, IType t) { if (placed.TryGetValue(key, out int at)) return at; at = placed[key] = statics; staticRefs.AddRange(RefsOf(t).Select(r => r + at)); statics += Slots(t); return at; }

	// ---- The steps of a method

	/// What lies on the stack. `Back`: a place that stands for a value the game has: what is changed there goes back with its method.
	class E { public char K; public IType T; public int N = 1; public (int On, int At, int N, IMethod Set)? Back; public int Fn = -1; }
	static readonly Dictionary<ILOpCode, int> Two = new() { [ILOpCode.Add] = 0, [ILOpCode.Sub] = 1, [ILOpCode.Mul] = 2, [ILOpCode.Div] = 3, [ILOpCode.Rem] = 4, [ILOpCode.And] = 5, [ILOpCode.Or] = 6, [ILOpCode.Xor] = 7, [ILOpCode.Shl] = 8, [ILOpCode.Shr] = 9, [ILOpCode.Div_un] = 10, [ILOpCode.Rem_un] = 11, [ILOpCode.Shr_un] = 12, [ILOpCode.Add_ovf] = 0, [ILOpCode.Add_ovf_un] = 0, [ILOpCode.Sub_ovf] = 1, [ILOpCode.Sub_ovf_un] = 1, [ILOpCode.Mul_ovf] = 2, [ILOpCode.Mul_ovf_un] = 2 };
	static readonly Dictionary<ILOpCode, (int How, bool Not)> Jumps = new() { [ILOpCode.Beq] = (0, false), [ILOpCode.Bne_un] = (0, true), [ILOpCode.Bgt] = (1, false), [ILOpCode.Blt] = (2, false), [ILOpCode.Bgt_un] = (3, false), [ILOpCode.Blt_un] = (4, false), [ILOpCode.Ble] = (1, true), [ILOpCode.Bge] = (2, true), [ILOpCode.Ble_un] = (3, true), [ILOpCode.Bge_un] = (4, true) };
	static ILOpCode Long(ILOpCode o) => o >= ILOpCode.Br_s && o <= ILOpCode.Blt_un_s ? o + (ILOpCode.Br - ILOpCode.Br_s) : o == ILOpCode.Leave_s ? ILOpCode.Leave : o;

	/// Of .NET's own library only what is plain enough to be read from there.
	static readonly HashSet<string> Small = new() { "System.Collections.Generic.KeyValuePair`2", "System.Nullable`1", "System.ValueTuple`2", "System.ValueTuple`3", "System.ValueTuple`4", "System.Range", "System.Index", "System.TimeSpan" };
	void Compile(M g)
	{
		var m = g.Of; var code = g.Code; string who = g.Key.Split('(')[0]; void W(Op o, int a = 0) { if (a < 0 || a >= 1 << 24) throw new NotKnown("a number that is too large"); code.Add((uint)o | (uint)a << 8); } void X(int v) => code.Add((uint)v);
		void Miss(string what) { if (!Missing.TryGetValue(what, out var by)) Missing[what] = by = new(StringComparer.Ordinal); by.Add(who); W(Op.MISS, Index(missing, what)); }
		if (m.MemberDefinition is IMethod reads && reads.ParentModule == kit && reads.GetAttributes().Any(a => a.AttributeType.Name == "ReadsAttribute")) foreach (var a in m.TypeArguments) Form(a);
		if (Native(m)) { if (g.Args > 0) { W(Op.LDN, 0); X(g.Args); } W(Op.NATIVE, Index(natives, m.DeclaringTypeDefinition.Name + "." + m.Name)); X(g.Args | g.Back << 16); W(Op.RET); g.Most = g.Args + 2; return; }
		if (m.IsConstructor && m.Parameters.Count == 0 && m.DeclaringTypeDefinition?.ReflectionName is "System.Object" or "System.EventArgs") { W(Op.RET); g.Most = 1; return; }
		// The Terraria of the user is not looked into: what the kit has not is missing.
		if (!m.HasBody || m.DeclaringTypeDefinition is { } dt && !Mine(dt) && !Small.Contains(dt.ReflectionName)) { Miss(who); return; }
		if (!Mine(m.DeclaringTypeDefinition)) { Foreign.Add(who); if (m.DeclaringTypeDefinition.Name is "ThrowHelper" or "SR") { Miss("a mistake of .NET's: " + m.Name); return; } }
		try { Steps(g, W, X, Miss, code); }
		catch (NotKnown e) { code.Clear(); g.Eh.Clear(); Miss(who + ": " + e.Message); }
	}
	void Steps(M g, Action<Op, int> W0, Action<int> X, Action<string> Miss, List<uint> code)
	{
		void W(Op o, int a = 0) => W0(o, a);
		var m = g.Of; var def = (IMethod)m.MemberDefinition; var module = (MetadataModule)def.ParentModule; var md = module.MetadataFile.Metadata; var h = (MethodDefinitionHandle)def.MetadataToken; var body = module.MetadataFile.GetMethodBody(md.GetMethodDefinition(h).RelativeVirtualAddress);
		var owner = Map(m.DeclaringType); var sub = new TypeParameterSubstitution(owner.TypeArguments.ToArray(), m.TypeArguments.Select(Map).ToArray()); var context = new GenericContext(def.DeclaringTypeDefinition.TypeParameters, def.TypeParameters); IType Real(IType t) => Map(t.AcceptVisitor(sub)); IType TypeAt(int token) => Real(module.ResolveType(MetadataTokens.EntityHandle(token), context));
		// Where what it is given and its own variables lie.
		var args = new List<(int At, IType T)>(); int at = 0; if (!m.IsStatic) { args.Add((0, IsValue(owner) ? new ByReferenceType(owner) : owner)); at = 1; } foreach (var p in m.Parameters) { var t = Map(p.Type); args.Add((at, t)); at += Slots(t); }
		var locals = new List<(int At, IType T)>(); int begin = at; if (!body.LocalSignature.IsNil) foreach (var l in module.DecodeLocalSignature(body.LocalSignature, context)) { var t = Real(l is PinnedType pin ? pin.ElementType : l); locals.Add((at, t)); at += Slots(t); } int Temp(int n) { int a = at; at += n; return a; }
		var stack = new List<E>(); int depth = 0, most = 0; void Push(E e) { stack.Add(e); depth += e.N; most = Math.Max(most, depth); } E Pop() { if (stack.Count == 0) throw new NotKnown("its steps are not understood"); var e = stack[^1]; stack.RemoveAt(stack.Count - 1); depth -= e.N; return e; } void PushT(IType t) { if (t.Kind != TypeKind.Void) Push(new E { K = K(t), T = t, N = Slots(t) }); }
		var words = new Dictionary<int, int>(); var fix = new List<(int Word, int To)>(); var tables = new HashSet<int>(); var shapes = new Dictionary<int, List<E>>(); void Jump(Op o, int to) { fix.Add((code.Count, to)); W(o); shapes.TryAdd(to, stack.ToList()); }
		void Shows(int a, int n) { for (int i = 0; i < n; i++) g.Shown.Add(a + i); W(Op.LDA, a); }
		void Load(int a, int n) { if (n == 1) W(Op.LD, a); else { W(Op.LDN, a); X(n); } } void Store(int a, int n) { if (n == 1) W(Op.ST, a); else { W(Op.STN, a); X(n); } }
		int NumberOf(char k) => k switch { 'i' => 0, 'f' => 2, 'd' => 3, _ => 1 };
		char Alike() { var (y, x) = (stack[^1], stack[^2]); char a = x.K, b = y.K; if (a == b || NumberOf(a) == 1 && NumberOf(b) == 1) return a; char to = a == 'd' || b == 'd' ? 'd' : a == 'f' || b == 'f' ? 'f' : 'l'; int c1 = to == 'd' ? 9 : to == 'f' ? 8 : 6; if (b != to && NumberOf(b) != NumberOf(to)) W(Op.CONV, NumberOf(b) * 16 + c1); if (a != to && NumberOf(a) != NumberOf(to)) { int t = Temp(1); W(Op.ST, t); W(Op.CONV, NumberOf(a) * 16 + c1); W(Op.LD, t); } return to; }
		void Begin(IType t) { if (Name(t) == Name(owner) && m.Name == ".cctor") return; var i = Init(Info(t)); if (i.Init > 0) W(Op.INIT, i.Id); }
		void Back(E e) { if (e.Back is { Set: { } set } b) { if (b.On >= 0) W(Op.LD, b.On); Load(b.At, b.N); Plainly(set); } }
		// The arguments are on the stack; the kind is known.
		void Plainly(IMethod t) { int n = (t.IsStatic ? 0 : 1) + t.Parameters.Sum(p => Slots(Map(p.Type))), back = Slots(Map(t.ReturnType)); if (Native(t)) { if (back > 1) throw new NotKnown(t.Name + " of the port gives back more than one"); W(Op.NATIVE, Index(natives, t.DeclaringTypeDefinition.Name + "." + t.Name)); X(n | back << 16); } else { if (t.IsStatic) Begin(Map(t.DeclaringType)); W(Op.CALL, Get(t).Id); } }
		void Asks(IMethod t) { if (t.IsStatic || !(t.IsVirtual || t.IsAbstract || t.IsOverride || t.DeclaringType.Kind == TypeKind.Interface) || Name(Map(t.DeclaringType)) != "System.Object" && t.DeclaringTypeDefinition.IsSealed) { Plainly(t); return; } W(Op.VCALL, Asked(t).Id); X(t.Parameters.Sum(p => Slots(Map(p.Type)))); }
		IField lastField = null; IType only = null;
		void Call(IMethod raw, bool asks)
		{
			var con = only; only = null; var given = raw.Parameters.Select(p => Map(p.Type)).ToList(); int n = given.Sum(Slots); var outs = new List<E>(); for (int i = 0; i < given.Count; i++) outs.Add(Pop()); if (!raw.IsStatic) outs.Add(Pop()); var back = Map(raw.ReturnType); string of = Name(Map(raw.DeclaringType)); bool looks = raw.Name.StartsWith("get_") || raw.Name is "Equals" or "GetHashCode" or "ToString";
			if (Map(raw.DeclaringType).Kind == TypeKind.Delegate && raw.Name == "Invoke") { g.Gives[code.Count] = Slots(back); W(Op.DELINV, n); PushT(back); return; }
			// A place taken for one of another kind, or for a number and back, is the same one.
			if (of == "Core.Raws" || of == "System.Runtime.CompilerServices.Unsafe" && raw.Name == "As" && given.Count == 1 && given[0].Kind == TypeKind.ByReference) { Push(new E { K = K(back), T = back, Back = outs[0].Back }); return; }
			if (raw.Name == "InitializeArray" && lastField != null) { W(Op.POP, 1); Data(lastField); lastField = null; return; }
			// The kit's own for all objects (`ToString`) is only for those that have none.
			void Which(IMethod t) { if (t.IsStatic && !raw.IsStatic && (raw.IsVirtual || raw.IsAbstract || raw.IsOverride) && Map(raw.DeclaringType) is not ArrayType && raw.DeclaringTypeDefinition is { IsSealed: false }) { W(Op.VCALL, Asked(raw).Id); X(n); } else Asks(t); }
			var t = Find(raw); if (t == null && con != null) t = raw; if (t == null) { Miss(of + "." + raw.Name + "(" + string.Join(", ", raw.Parameters.Select(p => p.Type.Name)) + ")"); PushT(back); return; }
			if (con != null)
			{
				if (!IsValue(con)) { W(Op.DEREF, n); Which(t); }
				else { var does = Impl(con, t) ?? throw new NotKnown(Name(con) + " does not do " + raw.Name); bool boxed = !Same(Map(does.DeclaringType).GetDefinition(), con.GetDefinition()) && !(does.IsStatic && does.Parameters.Count > 0 && does.Parameters[0].Type.Kind == TypeKind.ByReference); if (boxed) { W(Op.BOXAT, n); X(Made(con).Id); } Plainly(does); }
			}
			else if (asks) Which(t); else Plainly(t);
			PushT(back); if (!looks) foreach (var e in outs) Back(e);
		}
		void Data(IField f) { var fd = (IField)f.MemberDefinition; var fm = (MetadataModule)fd.ParentModule; var row = fm.MetadataFile.Metadata.GetFieldDefinition((FieldDefinitionHandle)fd.MetadataToken); var elem = stackElem; int size = Code(elem) switch { KnownTypeCode.Boolean or KnownTypeCode.Byte or KnownTypeCode.SByte => 1, KnownTypeCode.Char or KnownTypeCode.Int16 or KnownTypeCode.UInt16 => 2, KnownTypeCode.Int64 or KnownTypeCode.UInt64 or KnownTypeCode.Double => 8, _ => 4 }; var r = fm.MetadataFile.GetSectionData(row.GetRelativeVirtualAddress()).GetReader(); g.Gives[code.Count] = arrayCount; W(Op.ARRDATA, size == 8 ? 2 : 1); for (int i = 0; i < arrayCount; i++) switch (Code(elem)) { case KnownTypeCode.Boolean or KnownTypeCode.Byte: X(r.ReadByte()); break; case KnownTypeCode.SByte: X(r.ReadSByte()); break; case KnownTypeCode.Int16: X(r.ReadInt16()); break; case KnownTypeCode.Char or KnownTypeCode.UInt16: X(r.ReadUInt16()); break; default: X(r.ReadInt32()); if (size == 8) X(r.ReadInt32()); break; } }
		// A variable: its place in the object, or the methods the kit has instead.
		// What each `Main` or the like has in the game the kit may have once for all: who has it is then not asked.
		bool once = false;
		(int At, IType T, IMethod Get, IMethod Set, IType Owner)? Var(int token)
		{
			var f = (IField)((IField)module.ResolveEntity(MetadataTokens.EntityHandle(token), context)).Specialize(sub); var on = Map(f.DeclaringType); string fn = f.Name; once = false;
			for (var x = on; x != null; x = Base(x)) if (x.GetDefinition() is { } d)
			{
				// What .NET sets itself: only what the kit says (`string.Empty`).
				if (f.IsStatic && !Mine(d)) { if (helps.TryGetValue(d.ReflectionName, out var said) && said.Properties.FirstOrDefault(y => y.Name == fn) is { Getter: { } known }) return (0, Map(known.ReturnType), known, null, x); if (!Small.Contains(d.ReflectionName)) break; }
				// A constant has no place to be read from: the kit must have it as a variable where the library has.
				if (d.Fields.FirstOrDefault(y => y.Name == fn && !y.IsConst) is { } v) { var vt = Map(v.Type.AcceptVisitor(x.GetSubstitution())); once = v.IsStatic && !f.IsStatic; if (v.IsStatic) return (Static(Name(x) + "::" + fn, vt), vt, null, null, x); return (Info(x).Fields[Name(d) + "::" + fn].At, vt, null, null, x); }
				if (d.Properties.FirstOrDefault(y => y.Name == fn && y.Getter != null) is { } p) { once = p.IsStatic && !f.IsStatic; return (0, Map(p.ReturnType.AcceptVisitor(x.GetSubstitution())), With(p.Getter, x, Array.Empty<IType>()), p.Setter == null ? null : With(p.Setter, x, Array.Empty<IType>()), x); }
			}
			Miss(Name(on) + "." + fn); lostType = Map(f.Type); return null;
		}
		var r = body.GetILReader(); var handlers = body.ExceptionRegions; bool fall = true;
		while (r.RemainingBytes > 0)
		{
			int il = r.Offset; if (!fall) { stack.Clear(); depth = 0; if (shapes.TryGetValue(il, out var s0)) foreach (var e in s0) Push(e); foreach (var e in handlers) if (e.HandlerOffset == il && e.Kind is ExceptionRegionKind.Catch or ExceptionRegionKind.Filter || e.Kind == ExceptionRegionKind.Filter && e.FilterOffset == il) Push(new E { K = 'o', T = c.FindType(KnownTypeCode.Object) }); } words[il] = code.Count; foreach (var e in handlers) if (e.HandlerOffset == il && e.Kind is ExceptionRegionKind.Catch or ExceptionRegionKind.Filter && e.HandlerOffset == il || e.Kind == ExceptionRegionKind.Filter && e.FilterOffset == il) W(Op.CATCH); fall = true;
			var o = ILParser.DecodeOpCode(ref r); int Index1() => o.ToString().EndsWith("_s") ? r.ReadByte() : r.ReadUInt16();
			switch (o)
			{
				case ILOpCode.Nop or ILOpCode.Break or ILOpCode.Volatile or ILOpCode.Readonly or ILOpCode.Tail: break; case ILOpCode.Unaligned: r.ReadByte(); break; case ILOpCode.Constrained: only = TypeAt(r.ReadInt32()); break;
				case ILOpCode.Ldarg_0 or ILOpCode.Ldarg_1 or ILOpCode.Ldarg_2 or ILOpCode.Ldarg_3 or ILOpCode.Ldarg_s or ILOpCode.Ldarg: { var a = args[o <= ILOpCode.Ldarg_3 ? o - ILOpCode.Ldarg_0 : Index1()]; Load(a.At, Slots(a.T)); PushT(a.T); break; }
				case ILOpCode.Ldloc_0 or ILOpCode.Ldloc_1 or ILOpCode.Ldloc_2 or ILOpCode.Ldloc_3 or ILOpCode.Ldloc_s or ILOpCode.Ldloc: { var a = locals[o <= ILOpCode.Ldloc_3 ? o - ILOpCode.Ldloc_0 : Index1()]; Load(a.At, Slots(a.T)); PushT(a.T); break; }
				case ILOpCode.Stloc_0 or ILOpCode.Stloc_1 or ILOpCode.Stloc_2 or ILOpCode.Stloc_3 or ILOpCode.Stloc_s or ILOpCode.Stloc: { var a = locals[o <= ILOpCode.Stloc_3 ? o - ILOpCode.Stloc_0 : Index1()]; As(a.T); Pop(); Store(a.At, Slots(a.T)); break; }
				case ILOpCode.Starg_s or ILOpCode.Starg: { var a = args[Index1()]; As(a.T); Pop(); Store(a.At, Slots(a.T)); break; } case ILOpCode.Ldarga_s or ILOpCode.Ldarga: { var a = args[Index1()]; Shows(a.At, Slots(a.T)); PushT(new ByReferenceType(a.T)); break; } case ILOpCode.Ldloca_s or ILOpCode.Ldloca: { var a = locals[Index1()]; Shows(a.At, Slots(a.T)); PushT(new ByReferenceType(a.T)); break; }
				case ILOpCode.Ldnull: W(Op.C32); X(0); Push(new E { K = 'o', T = c.FindType(KnownTypeCode.Object) }); break; case >= ILOpCode.Ldc_i4_m1 and <= ILOpCode.Ldc_i4_8: arrayCount = (int)o - (int)ILOpCode.Ldc_i4_0; W(Op.C32); X(arrayCount); PushT(c.FindType(KnownTypeCode.Int32)); break;
				case ILOpCode.Ldc_i4_s: arrayCount = r.ReadSByte(); W(Op.C32); X(arrayCount); PushT(c.FindType(KnownTypeCode.Int32)); break; case ILOpCode.Ldc_i4: arrayCount = r.ReadInt32(); W(Op.C32); X(arrayCount); PushT(c.FindType(KnownTypeCode.Int32)); break;
				case ILOpCode.Ldc_r4: W(Op.C32); X(r.ReadInt32()); PushT(c.FindType(KnownTypeCode.Single)); break; case ILOpCode.Ldc_i8 or ILOpCode.Ldc_r8: { long v = r.ReadInt64(); W(Op.C64); X((int)v); X((int)(v >> 32)); PushT(c.FindType(o == ILOpCode.Ldc_i8 ? KnownTypeCode.Int64 : KnownTypeCode.Double)); break; }
				case ILOpCode.Ldstr: W(Op.STR, Index(texts, ILParser.DecodeUserString(ref r, md))); PushT(c.FindType(KnownTypeCode.String)); break; case ILOpCode.Dup: { var e = stack[^1]; W(Op.DUP, e.N); Push(e); break; } case ILOpCode.Pop: W(Op.POP, Pop().N); break;
				case ILOpCode.Neg: W(Op.NEG, NumberOf(stack[^1].K)); break; case ILOpCode.Not: W(Op.NOT, stack[^1].K == 'i' ? 0 : 1); break;
				case ILOpCode.Shl or ILOpCode.Shr or ILOpCode.Shr_un: { Pop(); W(Op.BIN, Two[o] * 4 + NumberOf(stack[^1].K)); break; }
				case var _ when Two.TryGetValue(o, out int two): { char k = Alike(); Pop(); var x = Pop(); W(Op.BIN, two * 4 + NumberOf(k)); Push(new E { K = k == 'o' ? 'l' : k, T = x.T }); break; }
				case ILOpCode.Ceq or ILOpCode.Cgt or ILOpCode.Cgt_un or ILOpCode.Clt or ILOpCode.Clt_un: { char k = Alike(); Pop(); Pop(); W(Op.CMP, (o switch { ILOpCode.Ceq => 0, ILOpCode.Cgt => 1, ILOpCode.Clt => 2, ILOpCode.Cgt_un => 3, _ => 4 }) * 4 + NumberOf(k)); PushT(c.FindType(KnownTypeCode.Int32)); break; }
				case ILOpCode.Conv_i1 or ILOpCode.Conv_ovf_i1 or ILOpCode.Conv_ovf_i1_un: Conv(0, 'i'); break; case ILOpCode.Conv_u1 or ILOpCode.Conv_ovf_u1 or ILOpCode.Conv_ovf_u1_un: Conv(1, 'i'); break; case ILOpCode.Conv_i2 or ILOpCode.Conv_ovf_i2 or ILOpCode.Conv_ovf_i2_un: Conv(2, 'i'); break; case ILOpCode.Conv_u2 or ILOpCode.Conv_ovf_u2 or ILOpCode.Conv_ovf_u2_un: Conv(3, 'i'); break;
				case ILOpCode.Conv_i4 or ILOpCode.Conv_ovf_i4 or ILOpCode.Conv_ovf_i4_un: Conv(4, 'i'); break; case ILOpCode.Conv_u4 or ILOpCode.Conv_ovf_u4 or ILOpCode.Conv_ovf_u4_un: Conv(5, 'i'); break; case ILOpCode.Conv_i8 or ILOpCode.Conv_ovf_i8 or ILOpCode.Conv_ovf_i8_un or ILOpCode.Conv_i or ILOpCode.Conv_ovf_i or ILOpCode.Conv_ovf_i_un: Conv(6, 'l'); break; case ILOpCode.Conv_u8 or ILOpCode.Conv_ovf_u8 or ILOpCode.Conv_ovf_u8_un or ILOpCode.Conv_u or ILOpCode.Conv_ovf_u or ILOpCode.Conv_ovf_u_un: Conv(7, 'l'); break;
				case ILOpCode.Conv_r4: Conv(8, 'f'); break; case ILOpCode.Conv_r8: Conv(9, 'd'); break; case ILOpCode.Conv_r_un: Conv(10, 'd'); break;
				case ILOpCode.Br or ILOpCode.Br_s: Jump(Op.BR, ILParser.DecodeBranchTarget(ref r, o)); fall = false; break; case ILOpCode.Brtrue or ILOpCode.Brtrue_s: { int to = ILParser.DecodeBranchTarget(ref r, o); Pop(); Jump(Op.BRT, to); break; } case ILOpCode.Brfalse or ILOpCode.Brfalse_s: { int to = ILParser.DecodeBranchTarget(ref r, o); Pop(); Jump(Op.BRF, to); break; }
				case var _ when Jumps.TryGetValue(Long(o), out var j): { int to = ILParser.DecodeBranchTarget(ref r, o); char k = Alike(); Pop(); Pop(); int how = j.How; if (j.Not && how is 1 or 2 && j.Not && k is 'f' or 'd') how = how == 1 ? 3 : 4; else if (j.Not && how is 3 or 4 && k is 'f' or 'd') how = how == 3 ? 1 : 2; W(Op.CMP, how * 4 + NumberOf(k)); Jump(j.Not ? Op.BRF : Op.BRT, to); break; }
				case ILOpCode.Switch: { var to = ILParser.DecodeSwitchTargets(ref r); Pop(); W(Op.SWITCH, to.Length); foreach (int x in to) { fix.Add((code.Count, x)); tables.Add(code.Count); X(0); shapes.TryAdd(x, stack.ToList()); } break; }
				case ILOpCode.Ret: if (stack.Count > 0) As(Map(m.ReturnType)); W(Op.RET); fall = false; break; case ILOpCode.Throw: Pop(); W(Op.THROW); fall = false; break; case ILOpCode.Rethrow: W(Op.RETHROW); fall = false; break; case ILOpCode.Endfinally: W(Op.ENDFIN); fall = false; break; case ILOpCode.Leave or ILOpCode.Leave_s: { int to = ILParser.DecodeBranchTarget(ref r, o); fix.Add((code.Count, to)); W(Op.LEAVE); fall = false; break; }
				case ILOpCode.Call or ILOpCode.Callvirt: { var t = module.ResolveMethod(MetadataTokens.EntityHandle(r.ReadInt32()), context).Specialize(sub); Fill(t); Call(t, o == ILOpCode.Callvirt); break; }
				case ILOpCode.Newobj:
				{
					var t = module.ResolveMethod(MetadataTokens.EntityHandle(r.ReadInt32()), context).Specialize(sub); var of = Map(t.DeclaringType); Fill(t); int n = t.Parameters.Sum(p => Slots(Map(p.Type))); foreach (var _ in t.Parameters) Pop();
					if (of.Kind == TypeKind.Delegate) { W(Op.NEWDEL, Made(of).Id); PushT(of); break; } var f = Find(t); if (f == null) { Miss("new " + Name(of) + "(" + string.Join(", ", t.Parameters.Select(p => p.Type.Name)) + ")"); PushT(of); break; } if (f.IsStatic) { Plainly(f); PushT(of); break; }
					Begin(of); if (IsValue(of)) { W(Op.NEWVAL, Slots(of)); depth += Slots(of) + 1; most = Math.Max(most, depth + n); depth -= Slots(of) + 1; } else W(Op.NEWOBJ, Made(of).Id); most = Math.Max(most, depth + n + 2); X(Get(f).Id); X(n + 0); PushT(of); break;
				}
				case ILOpCode.Ldfld:
				{
					var v = Var(r.ReadInt32()); var e = Pop(); if (v == null) { PushT(lostType); break; } var (a, t, get, _, on) = v.Value; if (once) { W(Op.POP, e.N); if (get != null) Plainly(get); else { Begin(on); W(Op.LDS, a); X(Slots(t)); } PushT(t); break; } if (get != null) { Asks(get); PushT(t); break; }
					if (e.K == 's') { W(Op.PICK, e.N); X(a); X(Slots(t)); } else { W(Op.LDF, a); X(Slots(t)); } PushT(t); break;
				}
				case ILOpCode.Ldflda:
				{
					var v = Var(r.ReadInt32()); var e = Pop(); if (v == null) { PushT(new ByReferenceType(lostType)); break; } var (a, t, get, set, whose) = v.Value; if (once) { W(Op.POP, e.N); if (get != null) { int n1 = Slots(t), to1 = Temp(n1); Plainly(get); Store(to1, n1); Shows(to1, n1); Push(new E { K = 'o', T = new ByReferenceType(t), Back = (-1, to1, n1, set) }); break; } Begin(whose); W(Op.LDSA, a); PushT(new ByReferenceType(t)); break; }
					if (get != null) { int on = Temp(1), n = Slots(t), to = Temp(n); W(Op.ST, on); W(Op.LD, on); Asks(get); Store(to, n); Shows(to, n); Push(new E { K = 'o', T = new ByReferenceType(t), Back = (on, to, n, set) }); break; } W(Op.ADDA, a); Push(new E { K = 'o', T = new ByReferenceType(t), Back = e.Back }); break;
				}
				case ILOpCode.Stfld: { var v = Var(r.ReadInt32()); if (v == null) { Pop(); Pop(); break; } var (a, t, get, set, whose) = v.Value; As(t); Pop(); var on = Pop(); if (once) { int n1 = Slots(t); if (get == null) { Begin(whose); W(Op.STS, a); X(n1); } else if (set == null) Miss("a change of " + get.Name[4..]); else Plainly(set); W(Op.POP, on.N); break; } if (get != null) { if (set == null) Miss("a change of " + get.Name[4..]); else Asks(set); } else { W(Op.STF, a); X(Slots(t)); Back(on); } break; }
				case ILOpCode.Ldsfld: { var v = Var(r.ReadInt32()); if (v == null) { PushT(lostType); break; } var (a, t, get, _, on) = v.Value; if (get != null) Plainly(get); else { Begin(on); W(Op.LDS, a); X(Slots(t)); } PushT(t); break; }
				case ILOpCode.Ldsflda: { var v = Var(r.ReadInt32()); if (v == null) { PushT(new ByReferenceType(lostType)); break; } var (a, t, get, set, on) = v.Value; if (get != null) { int n = Slots(t), to = Temp(n); Plainly(get); Store(to, n); Shows(to, n); Push(new E { K = 'o', T = new ByReferenceType(t), Back = (-1, to, n, set) }); break; } Begin(on); W(Op.LDSA, a); PushT(new ByReferenceType(t)); break; }
				case ILOpCode.Stsfld: { var v = Var(r.ReadInt32()); if (v == null) { Pop(); break; } var (a, t, get, set, on) = v.Value; As(t); Pop(); if (get != null) { if (set == null) Miss("a change of " + get.Name[4..]); else Plainly(set); } else { Begin(on); W(Op.STS, a); X(Slots(t)); } break; }
				// `stackalloc X[n]` with a `Span` made of it at once: the kit makes a list of n.
				case ILOpCode.Sizeof: { TypeAt(r.ReadInt32()); W(Op.C32); X(1); PushT(c.FindType(KnownTypeCode.Int32)); break; } case ILOpCode.Localloc: Pop(); W(Op.POP, 1); W(Op.C32); X(0); Push(new E { K = 'o', T = c.FindType(KnownTypeCode.Object) }); break;
				case ILOpCode.Newarr: { var t = TypeAt(r.ReadInt32()); Pop(); stackElem = t; var a = new ArrayType(c, t); W(Op.NEWARR, Made(a).Id); PushT(a); break; } case ILOpCode.Ldlen: { var e = Pop(); W(Op.LDLEN, e.T is ArrayType a ? Slots(a.ElementType) : 1); PushT(c.FindType(KnownTypeCode.IntPtr)); break; }
				case ILOpCode.Ldelem: { var t = TypeAt(r.ReadInt32()); Pop(); Pop(); W(Op.LDELEM, Slots(t)); PushT(t); break; } case ILOpCode.Ldelema: { var t = TypeAt(r.ReadInt32()); Pop(); Pop(); W(Op.LDELEMA, Slots(t)); PushT(new ByReferenceType(t)); break; } case ILOpCode.Stelem: { var t = TypeAt(r.ReadInt32()); As(t); Pop(); Pop(); Pop(); W(Op.STELEM, Slots(t)); break; }
				case ILOpCode.Ldelem_ref: { Pop(); var e = Pop(); W(Op.LDELEM, 1); PushT(e.T is ArrayType a ? a.ElementType : c.FindType(KnownTypeCode.Object)); break; } case >= ILOpCode.Ldelem_i1 and <= ILOpCode.Ldelem_r8: { Pop(); Pop(); W(Op.LDELEM, 1); PushT(c.FindType(o switch { ILOpCode.Ldelem_r4 => KnownTypeCode.Single, ILOpCode.Ldelem_r8 => KnownTypeCode.Double, ILOpCode.Ldelem_i8 or ILOpCode.Ldelem_i => KnownTypeCode.Int64, _ => KnownTypeCode.Int32 })); break; }
				case >= ILOpCode.Stelem_i and <= ILOpCode.Stelem_ref: Pop(); Pop(); Pop(); W(Op.STELEM, 1); break;
				case ILOpCode.Ldobj: { var t = TypeAt(r.ReadInt32()); Pop(); W(Op.LDF, 0); X(Slots(t)); PushT(t); break; } case ILOpCode.Stobj: { var t = TypeAt(r.ReadInt32()); As(t); Pop(); var on = Pop(); W(Op.STF, 0); X(Slots(t)); Back(on); break; }
				case ILOpCode.Cpobj: { var t = TypeAt(r.ReadInt32()); Pop(); var on = Pop(); W(Op.LDF, 0); X(Slots(t)); W(Op.STF, 0); X(Slots(t)); most = Math.Max(most, depth + Slots(t) + 2); Back(on); break; }
				case ILOpCode.Ldind_ref: { var e = Pop(); W(Op.LDF, 0); X(1); PushT(e.T is ByReferenceType b ? b.ElementType : c.FindType(KnownTypeCode.Object)); break; } case >= ILOpCode.Ldind_i1 and <= ILOpCode.Ldind_r8: { Pop(); W(Op.LDF, 0); X(1); PushT(c.FindType(o switch { ILOpCode.Ldind_r4 => KnownTypeCode.Single, ILOpCode.Ldind_r8 => KnownTypeCode.Double, ILOpCode.Ldind_i8 or ILOpCode.Ldind_i => KnownTypeCode.Int64, _ => KnownTypeCode.Int32 })); break; }
				case (>= ILOpCode.Stind_ref and <= ILOpCode.Stind_r8) or ILOpCode.Stind_i: { Pop(); var on = Pop(); W(Op.STF, 0); X(1); Back(on); break; } case ILOpCode.Initobj: { var t = TypeAt(r.ReadInt32()); var on = Pop(); W(Op.ZERO, Slots(t)); Back(on); break; }
				case ILOpCode.Box: { var t = TypeAt(r.ReadInt32()); if (!IsValue(t)) break; Pop(); if (Name(t).StartsWith("System.Nullable`1")) W(Op.BOXN, Made(t.TypeArguments[0]).Id); else W(Op.BOX, Made(t).Id); PushT(c.FindType(KnownTypeCode.Object)); break; }
				case ILOpCode.Unbox_any: { var t = TypeAt(r.ReadInt32()); Pop(); if (!IsValue(t)) W(Op.CAST, CastTo(t)); else if (Name(t).StartsWith("System.Nullable`1")) W(Op.UNBOXN, Slots(t.TypeArguments[0])); else { Made(t); W(Op.CAST, CastTo(t)); W(Op.LDF, 0); X(Slots(t)); } PushT(t); break; } case ILOpCode.Unbox: { var t = TypeAt(r.ReadInt32()); Pop(); Made(t); W(Op.CAST, CastTo(t)); PushT(new ByReferenceType(t)); break; }
				case ILOpCode.Isinst or ILOpCode.Castclass: { var t = TypeAt(r.ReadInt32()); Pop(); var to = Name(t).StartsWith("System.Nullable`1") ? t.TypeArguments[0] : t; W(o == ILOpCode.Isinst ? Op.ISINST : Op.CAST, CastTo(to)); PushT(IsValue(t) ? c.FindType(KnownTypeCode.Object) : t); break; }
				case ILOpCode.Ldftn: { var t = Find(module.ResolveMethod(MetadataTokens.EntityHandle(r.ReadInt32()), context).Specialize(sub)) ?? throw new NotKnown("a function that is not known"); W(Op.C32); X(Get(t).Id); PushT(c.FindType(KnownTypeCode.IntPtr)); break; } case ILOpCode.Ldvirtftn: { var t = Find(module.ResolveMethod(MetadataTokens.EntityHandle(r.ReadInt32()), context).Specialize(sub)) ?? throw new NotKnown("a function that is not known"); Pop(); W(Op.LDVF, Asked(t).Id); PushT(c.FindType(KnownTypeCode.IntPtr)); break; }
				case ILOpCode.Ldtoken: { var token = MetadataTokens.EntityHandle(r.ReadInt32()); var e = token.Kind == HandleKind.FieldDefinition ? module.ResolveEntity(token, context) as IField : null; if (e != null) { lastField = e; W(Op.C32); X(0); } else if (token.Kind is not (HandleKind.TypeDefinition or HandleKind.TypeReference or HandleKind.TypeSpecification)) { Miss("a method or variable as a value (ldtoken)"); W(Op.C32); X(0); } else { var tt = Real(module.ResolveType(token, context)); W(Op.C32); X(Made(tt).Id); ByName(tt); } Push(new E { K = 's', T = c.FindType(KnownTypeCode.Object) }); break; }
				case ILOpCode.Endfilter: { Pop(); int n = 0; while (!(handlers[n].Kind == ExceptionRegionKind.Filter && handlers[n].FilterOffset < il && handlers[n].HandlerOffset == r.Offset)) n++; W(Op.FILTER, n); fall = false; break; }
				default: throw new NotKnown("the step " + o);
			}
		}
		// A whole number into one with parts: only where .NET does it by itself.
		void As(IType t) { if (stack.Count == 0) return; char to = K(t), k = stack[^1].K; if (to == k || to is 's' or 'o' || k is 's' or 'o') return; if (to == 'f' && k == 'd') Conv(8, 'f'); else if (to == 'd' && k == 'f') Conv(9, 'd'); else if (to == 'l' && k == 'i') Conv(6, 'l'); else if (to == 'i' && k == 'l') Conv(4, 'i'); }
		void Conv(int to, char k) { var e = Pop(); if (e.K == 'o') { Push(new E { K = 'l', T = c.FindType(KnownTypeCode.Int64) }); return; } W(Op.CONV, NumberOf(e.K) * 16 + to); PushT(c.FindType(k switch { 'i' => KnownTypeCode.Int32, 'l' => KnownTypeCode.Int64, 'f' => KnownTypeCode.Single, _ => KnownTypeCode.Double })); }
		// The last argument may be a number of the other size.
		void Fill(IMethod t) { if (t.Parameters.Count > 0) As(Map(t.Parameters[^1].Type)); }
		words[body.GetILReader().Length] = code.Count; foreach (var (w, to) in fix) code[w] = tables.Contains(w) ? (uint)words[to] : code[w] & 255 | (uint)words[to] << 8;
		foreach (var e in handlers) { if (e.Kind == ExceptionRegionKind.Filter) { g.Eh.Add(new[] { 3u, (uint)words[e.TryOffset], (uint)words[e.TryOffset + e.TryLength], (uint)words[e.FilterOffset], (uint)words[e.HandlerOffset] }); continue; } int set = e.Kind == ExceptionRegionKind.Catch ? CastTo(TypeAt(MetadataTokens.GetToken(e.CatchType))) : 0; g.Eh.Add(new[] { e.Kind == ExceptionRegionKind.Catch ? 0u : e.Kind == ExceptionRegionKind.Fault ? 2u : 1u, (uint)words[e.TryOffset], (uint)words[e.TryOffset + e.TryLength], (uint)words[e.HandlerOffset], (uint)set }); }
		// For whoever looks for a mistake: which step of the program is which of the mod's.
		if (Environment.GetEnvironmentVariable("TMOD_STEPS") is { } look && g.Key.Split('(')[0].EndsWith(look)) { var q = body.GetILReader(); while (q.RemainingBytes > 0) { int il = q.Offset; var o = ILParser.DecodeOpCode(ref q); int from = q.Offset; ILParser.SkipOperand(ref q, o); int token = q.Offset - from == 4 ? BitConverter.ToInt32(body.GetILBytes(), from) : 0; string name = ""; try { if (token >> 24 is 4 or 6 or 10 or 43) name = module.ResolveEntity(MetadataTokens.EntityHandle(token), context)?.ReflectionName; } catch (Exception) { } Console.Error.WriteLine($"{look} {(words.TryGetValue(il, out int w) ? w : -1)} {o} {name}"); } }
		g.Locals = at - g.Args; g.Most = most + 8;
	}
	IType lostType, stackElem; int arrayCount;
}
