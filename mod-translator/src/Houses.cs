// Buildings kept in files (Calamity's `.csch`): the tiles come from the user's own copy of the mod and go into `houses.bin` beside the code, and
// `PlaceSchematic` becomes `House::place` (rt/src/houses.rs), which puts them as the mod's own function does.
using System; using System.Collections.Generic; using System.IO; using System.IO.Compression; using System.Linq; using System.Text;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp.Syntax; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	/// The buildings, or null where the mod has none.
	public byte[] Houses;
	static bool IsHouse(ITypeSymbol t) => t is IArrayTypeSymbol { Rank: 2, ElementType.Name: "SchematicMetaTile" };
	void ReadHouses()
	{
		var all = new List<(string Name, byte[] Data)>();
		foreach (var tree in C.SyntaxTrees) foreach (var s in tree.GetRoot().DescendantNodes().OfType<AssignmentExpressionSyntax>().Where(s => s.Left is ImplicitElementAccessSyntax && s.Right.ToString().Contains("LoadSchematic(")))
		{
			string name = ((ImplicitElementAccessSyntax)s.Left).ArgumentList.Arguments[0].Expression is { } k ? Model(tree).GetConstantValue(k).Value as string : null; var load = s.Right.DescendantNodesAndSelf().OfType<InvocationExpressionSyntax>().FirstOrDefault(i => i.ToString().Contains("LoadSchematic(") && i.ArgumentList.Arguments.Count == 1);
			if (name == null || load == null || Model(tree).GetConstantValue(load.ArgumentList.Arguments[0].Expression).Value is not string file) continue;
			try { all.Add((name, House(Mod.Files[file], s.Right.ToString().Contains("ShaveOffEdge")))); Report.Did("buildings"); } catch (Exception e) when (e is KeyNotFoundException or InvalidDataException or EndOfStreamException or IndexOutOfRangeException) { Report.Miss(file, "this building could not be read: " + e.Message); }
		}
		if (all.Count == 0) return; var to = new MemoryStream(); using var w = new BinaryWriter(to); w.Write((ushort)all.Count); foreach (var (n, d) in all) { w.Write(n); w.Write(d.Length); w.Write(d); } w.Flush(); Houses = to.ToArray();
	}
	byte[] House(byte[] file, bool shave)
	{
		byte[] sign = file[..4]; bool old = sign[1] is 20, wide = sign[1] is 68 || sign[0] == 31; if (sign[2] != 92 || sign[1] is not (20 or 68)) throw new InvalidDataException("it is of another kind"); int tiles = 625, walls = 316;
		// The number of kinds is that of the tModLoader it was saved with.
		if (!old) { tiles = Count("TileID") ?? throw new InvalidDataException("the number of vanilla's tiles is not known without tModLoader"); walls = Count("WallID") ?? throw new InvalidDataException("the number of vanilla's walls is not known without tModLoader"); }
		Stream from = new MemoryStream(file, 4, file.Length - 4); if (sign[3] == 192) from = new GZipStream(from, CompressionMode.Decompress); var plain = new MemoryStream(); from.CopyTo(plain); plain.Position = 0; using var r = new BinaryReader(plain, Encoding.UTF8); int N() => wide ? (int)r.ReadUInt32() : r.ReadUInt16();
		string[] Names1(string kind) => Enumerable.Range(0, N()).Select(_ => r.ReadString()).ToArray().Select(s => s == "_" ? "_" : ByClass(kind, s)?.Key ?? "").ToArray(); string[] ofTiles = Names1("ModTile"), ofWalls = Names1("ModWall");
		int kinds = N(); var to = new MemoryStream(); using var w = new BinaryWriter(to); foreach (var list in new[] { ofTiles, ofWalls }) { w.Write((ushort)list.Length); foreach (string s in list) w.Write(s); } if (kinds > 65535) throw new InvalidDataException("it has too many kinds of places"); w.Write((ushort)kinds);
		ushort Kind1(int n, int most, string[] own) => n < most ? (ushort)n : own[n - most] == "_" ? (ushort)0xFFFF : (ushort)(0x8000 | n - most);
		for (int i = 0; i < kinds; i++) { w.Write(Kind1(r.ReadUInt16(), tiles, ofTiles)); w.Write(Kind1(r.ReadUInt16(), walls, ofWalls)); w.Write(r.ReadBytes(2 + 4 + 4)); if (!old) r.ReadByte(); }
		int across = r.ReadUInt16(), down = r.ReadUInt16(); var at = new ushort[across, down]; for (int y = 0; y < down; y++) for (int x = 0; x < across; x++) at[x, y] = (ushort)N(); int less = shave ? 1 : 0;
		w.Write((ushort)(across - 2 * less)); w.Write((ushort)(down - 2 * less)); for (int x = less; x < across - less; x++) for (int y = less; y < down - less; y++) w.Write(at[x, y]); w.Flush(); return to.ToArray();
	}
	int? Count(string of) => C.GetTypeByMetadataName("Terraria.ID." + of)?.GetMembers("Count").OfType<IFieldSymbol>().FirstOrDefault() is { } f ? f.HasConstantValue ? Convert.ToInt32(f.ConstantValue) : C.GetTypeByMetadataName("Terraria.ID." + of).GetMembers().OfType<IFieldSymbol>().Where(x => x.HasConstantValue && x.Name != "Count").Max(x => Convert.ToInt32(x.ConstantValue)) + 1 : null;
	string HousePlace(IOperation o) => Bare(o) is IPropertyReferenceOperation { Property.IsIndexer: true, Instance: IMemberReferenceOperation { Member.Name: "TileMaps" }, Arguments: { Length: 1 } a } p && IsHouse(p.Type) ? $"House::of(HOUSES, &{E(a[0].Value)})" : null;
	string HouseCall(IInvocationOperation i, IMethodSymbol m, IOperation[] a)
	{
		if (m.Name == "GetLength" && i.Instance != null && IsHouse(i.Instance.Type)) return $"({E(i.Instance)}).size({E(a[0])})"; if (m.Name == "TryGetValue" && i.Instance is IMemberReferenceOperation { Member.Name: "TileMaps" } && IsHouse(a[1].Type)) { var h = P(a[1]); return $"{{ let h_ = House::of(HOUSES, &{E(a[0])}); {h.Pre} {h.Set("h_.clone()")} !h_.is_null() }}"; }
		if (m.Name != "PlaceSchematic" || Houses == null || a.Length != 6) return null; if (Value(a[5]) is not false) throw new Unknown(i, "a building the other way round"); var so = P(a[3]);
		string Fill(IOperation f)
		{
			while (f is IConversionOperation or IParenthesizedOperation or IDelegateCreationOperation) f = f is IDelegateCreationOperation d ? d.Target : Bare(f); if (f is IDefaultValueOperation || f.ConstantValue is { HasValue: true, Value: null }) return "{ }"; if (f is IConditionalOperation c) return $"if {E(c.Condition)} {{ {Fill(c.WhenTrue)} }} else {{ {Fill(c.WhenFalse)} }}";
			if (f is not IMethodReferenceOperation { Method: { DeclaringSyntaxReferences.Length: > 0 } g }) throw new Unknown(i, "what fills its chests"); return Own(g, null, new[] { "c_", "t_", "s_" }.Take(g.Parameters.Length).ToArray(), i) + ";";
		}
		if (!said.Contains("houses")) { said.Add("houses"); Report.Note(Where(m), "the machines that stand in its buildings (tile entities) are not put there"); }
		return $"{{ {so.Pre} let mut so_ = {so.Get}; House::of(HOUSES, &{E(a[0])}).place({E(a[1])}, ({E(a[2])}) as i32, &mut so_, &|c_: Chest, t_: i32, s_: bool| {{ {Fill(a[4])} }}); {so.Set("so_")} }}";
	}
	readonly HashSet<string> said = new();
}
