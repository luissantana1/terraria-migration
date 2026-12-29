// The file of a tModLoader mod: "TMOD", the version of tModLoader, a SHA-1 and a signature over the rest, then the mod's name, version and files, each by
// itself deflated. Among them: Info (its properties), NAME.dll (its code), pictures as .rawimg, sounds and texts as they were.
using System; using System.Collections.Generic; using System.IO; using System.IO.Compression; using System.Linq; using System.Security.Cryptography; using System.Text;

/// The files of a mod, unpacked each time they are asked for: a big mod has gigabytes of pictures.
class Packed : IEnumerable<KeyValuePair<string, byte[]>>
{
	readonly SortedDictionary<string, (byte[] B, int Long)> all = new(StringComparer.Ordinal);
	public void Add(string name, byte[] b, int full) => all[name] = (b, full);
	public IEnumerable<string> Keys => all.Keys;
	public int Long(string name) => all[name].Long;
	public byte[] this[string name] { get { var (b, n) = all[name]; if (n == b.Length) return b; var o = new byte[n]; using var d = new DeflateStream(new MemoryStream(b), CompressionMode.Decompress); d.ReadExactly(o); return o; } }
	public bool ContainsKey(string name) => all.ContainsKey(name);
	public bool TryGetValue(string name, out byte[] b) { b = all.ContainsKey(name) ? this[name] : null; return b != null; }
	public IEnumerator<KeyValuePair<string, byte[]>> GetEnumerator() { foreach (string k in all.Keys) yield return new(k, this[k]); }
	System.Collections.IEnumerator System.Collections.IEnumerable.GetEnumerator() => GetEnumerator();
}

class TmodFile
{
	public string Loader, Name, Version; public bool Whole = true;
	public readonly Packed Files = new();
	public readonly Dictionary<string, string> Info = new(); public readonly Dictionary<string, List<string>> Lists = new();
	const long Most = 2L << 30;

	/// `want`: only these of its files, without looking whether the whole is undamaged.
	public static TmodFile Read(string path, Func<string, bool> want = null)
	{
		using var s = File.OpenRead(path); using var r = new BinaryReader(s, Encoding.UTF8);
		if (Encoding.ASCII.GetString(r.ReadBytes(4)) != "TMOD") throw new InvalidDataException("this is no .tmod file");
		var t = new TmodFile { Loader = r.ReadString() };
		byte[] hash = r.ReadBytes(20); r.ReadBytes(256); r.ReadInt32();
		if (System.Version.TryParse(t.Loader, out var v) && v < new Version(0, 11)) throw new InvalidDataException("made for tModLoader " + t.Loader + ": too old (Terraria 1.3)");
		if (want == null) { long at = s.Position; t.Whole = SHA1.HashData(s).AsSpan().SequenceEqual(hash); s.Position = at; }
		t.Name = r.ReadString(); t.Version = r.ReadString();
		int n = r.ReadInt32(); if (n < 0 || n > 200000) throw new InvalidDataException("it says it has " + n + " files");
		var all = new List<(string Name, int Long, int Packed)>();
		for (int i = 0; i < n; i++) all.Add((r.ReadString().Replace('\\', '/'), r.ReadInt32(), r.ReadInt32()));
		if (all.Any(f => f.Long < 0 || f.Packed < 0) || all.Sum(f => (long)f.Long) > Most) throw new InvalidDataException("the sizes of its files are wrong");
		foreach (var f in all)
		{
			if (want?.Invoke(f.Name) == false) { s.Seek(f.Packed, SeekOrigin.Current); continue; }
			byte[] b = r.ReadBytes(f.Packed); if (b.Length != f.Packed) throw new EndOfStreamException("the file is cut off at " + f.Name);
			t.Files.Add(f.Name, b, f.Long);
		}
		t.ReadInfo(); return t;
	}

	static readonly HashSet<string> ListTags = new() { "dllReferences", "modReferences", "weakReferences", "sortAfter", "sortBefore" };
	static readonly HashSet<string> Flags = new() { "noCompile", "!playableOnPreview", "translationMod", "!hideCode", "!hideResources", "includeSource", "hideCode", "hideResources", "includePDB", "beta" };
	void ReadInfo()
	{
		if (!Files.TryGetValue("Info", out byte[] b)) return;
		using var r = new BinaryReader(new MemoryStream(b), Encoding.UTF8);
		try
		{
			for (string tag = r.ReadString(); tag.Length > 0; tag = r.ReadString())
				if (ListTags.Contains(tag)) { var l = Lists[tag] = new(); for (string e = r.ReadString(); e.Length > 0; e = r.ReadString()) l.Add(e); }
				else if (tag == "side") Info[tag] = r.ReadByte().ToString();
				else if (!Flags.Contains(tag)) Info[tag] = r.ReadString();
		}
		catch (EndOfStreamException) { }
	}

	/// For the test mod: the same format, without a signature.
	public static void Write(string path, string name, string version, string display, string author, IDictionary<string, byte[]> files, string[] needs)
	{
		var info = new MemoryStream(); var i = new BinaryWriter(info);
		foreach (string s in new[] { "author", author, "version", version, "displayName", display, "buildVersion", "2024.8.3.0" }.Concat(needs.Length > 0 ? needs.Prepend("modReferences").Append("") : needs).Append("")) i.Write(s);
		files = new Dictionary<string, byte[]>(files) { ["Info"] = info.ToArray() };
		var m = new MemoryStream(); var w = new BinaryWriter(m); w.Write(name); w.Write(version); w.Write(files.Count);
		var packed = files.Select(f => { var o = new MemoryStream(); using (var d = new DeflateStream(o, CompressionLevel.Optimal, true)) d.Write(f.Value); return (f.Key, f.Value, P: o.Length < f.Value.Length ? o.ToArray() : f.Value); }).ToList();
		foreach (var f in packed) { w.Write(f.Key); w.Write(f.Value.Length); w.Write(f.P.Length); }
		foreach (var f in packed) w.Write(f.P);
		byte[] all = m.ToArray(); using var s2 = File.Create(path); var h = new BinaryWriter(s2);
		h.Write(Encoding.ASCII.GetBytes("TMOD")); h.Write("2024.8.3.0"); h.Write(SHA1.HashData(all)); h.Write(new byte[256]); h.Write(all.Length); h.Write(all);
	}
}
