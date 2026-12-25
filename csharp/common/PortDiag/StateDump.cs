// Plan 75, 15b-0: writes the whole state of the running host, for the native game's checks (rust/crates/trs_game, tools/state-dump.sh).
//   STATE_DUMP=DIR  STATE_DUMP_TICKS=60,120   one file at the end of each of these ticks: DIR/state_000.bin, state_001.bin, ...; the host ends after the last
//   STATE_DUMP_RULES=tools/worldgen-translate/state.txt   what is not part of the state
// Every static field of the game's classes is written, whether the native state knows it or not, and every object they reach. So a field nobody
// thought of is reported by the check. The format is WorldGenDump's (csharp/worldgen/WorldGenDump.cs); the reader is trs_worldgen's dump.rs.
// A file holds what changed since the one before. Objects keep one number for the whole run, so shared references stay visible.
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text;

namespace Terraria.PortDiag;

internal static class StateDump
{
	private static readonly string Dir = Environment.GetEnvironmentVariable("STATE_DUMP");
	private static HashSet<long> _ticks;
	private static long _tick;
	private static int _state;
	private static List<string> _out, _in;
	private static readonly Dictionary<Type, bool> _outside = new Dictionary<Type, bool>();
	private static readonly Dictionary<Type, FieldInfo[]> _fields = new Dictionary<Type, FieldInfo[]>();
	private static readonly Dictionary<FieldInfo, PropertyInfo> _over = new Dictionary<FieldInfo, PropertyInfo>();
	private static readonly Dictionary<Type, byte[][]> _names = new Dictionary<Type, byte[][]>();
	private static readonly Dictionary<object, int> _ids = new Dictionary<object, int>(new ByRef());
	private static readonly Dictionary<string, ulong> _statics = new Dictionary<string, ulong>();
	private static readonly Dictionary<int, ulong> _objects = new Dictionary<int, ulong>();
	private static HashSet<int> _visited;
	private static Queue<object> _queue;
	private static ulong[] _columns;

	private sealed class ByRef : IEqualityComparer<object>
	{
		bool IEqualityComparer<object>.Equals(object a, object b) { return ReferenceEquals(a, b); }
		int IEqualityComparer<object>.GetHashCode(object o) { return RuntimeHelpers.GetHashCode(o); }
	}

	internal static void EndTick()
	{
		if (Dir == null || StateScene.Loaded) return;
		if (_ticks == null)
		{
			_ticks = new HashSet<long>((Environment.GetEnvironmentVariable("STATE_DUMP_TICKS") ?? "60").Split(',').Select(long.Parse));
			Rules();
		}
		if (!_ticks.Contains(++_tick)) return;
		int code = 0;
		try { if (StateScene.Name == "wires") StateScene.Play(Dir, Write); else Write(); }
		catch (Exception e) { Console.Error.WriteLine("[STATE] FAILED: " + e); code = 3; }
		if (code == 0 && _tick < _ticks.Max()) return;
		Console.Out.Flush();
		Environment.Exit(code);
	}

	private static void Rules()
	{
		var rules = File.ReadAllLines(Environment.GetEnvironmentVariable("STATE_DUMP_RULES")).Where(l => l.Length > 0 && l[0] != '#').ToList();
		_out = rules.Where(l => l.StartsWith("out ")).Select(l => l.Substring(4).Trim()).ToList();
		_in = rules.Where(l => l.StartsWith("in ")).Select(l => l.Substring(3).Trim()).ToList();
	}

	/// STATE_DUMP_TICKS=start or initialize (plan 75, 15b-2; tools/start-state.sh): the state without a world; then the process ends.
	/// state_000: `Program.RunGame` has set the server flag and the language, and every class has started, in the order of their names.
	/// state_001: start: after `Main.Initialize_Entities` alone; initialize: after vanilla's whole `Main.Initialize`.
	/// load (15b-3; tools/file-state.sh): state_001 as for initialize, then the character STATE_PLAYER is loaded and active (002), the world STATE_WORLD is
	/// loaded with Main.rand of seed 777 (003); then vanilla saves both, with nobody playing.
	internal static void Start()
	{
		string until = Environment.GetEnvironmentVariable("STATE_DUMP_TICKS");
		if (Dir == null || until != "start" && until != "initialize" && until != "load") return;
		int code = 0;
		try
		{
			Rules();
			_noTiles = true;
			Main.dedServ = true;
			Localization.LanguageManager.Instance.SetLanguage(Localization.GameCulture.DefaultCulture);
			foreach (Type t in Roots().Select(f => f.DeclaringType).Distinct())
				try { RuntimeHelpers.RunClassConstructor(t.TypeHandle); }
				catch (Exception e) { Console.WriteLine("[STATE] " + t.FullName + " does not start: " + (e.InnerException ?? e).Message); }
			if (!StateScene.Loaded) Write();
			if (until == "start")
			{
				typeof(Main).GetMethod("Initialize_Entities", BindingFlags.Instance | BindingFlags.NonPublic).Invoke(new Main(), null);
				Write();
				Console.Out.Flush();
				Environment.Exit(0);
			}
			var main = new Main();
			Lang.InitializeLegacyLocalization();
			Main.rand = new Utilities.UnifiedRandom(12345);
			Main.showSplash = false;
			typeof(Main).GetMethod("Initialize", BindingFlags.Instance | BindingFlags.NonPublic).Invoke(main, null);
			if (!StateScene.Loaded) Write();
			if (until == "load") Load();
		}
		catch (Exception e) { Console.Error.WriteLine("[STATE] FAILED: " + e); code = 3; }
		Console.Out.Flush();
		Environment.Exit(code);
	}
	private static bool _noTiles;

	private static void Load()
	{
		IO.PlayerFileData player = Player.GetFileData(Environment.GetEnvironmentVariable("STATE_PLAYER"), cloudSave: false);
		player.SetAsActive();
		if (!StateScene.Loaded) Write();
		Main.rand = new Utilities.UnifiedRandom(777);
		Main.ActiveWorldFileData = IO.WorldFile.GetAllMetadata(Environment.GetEnvironmentVariable("STATE_WORLD"), cloudSave: false);
		var time = System.Diagnostics.Stopwatch.StartNew();
		IO.WorldFile.LoadWorld();
		Console.WriteLine($"[STATE] load: {time.ElapsedMilliseconds} ms, failed: {WorldGen.loadFailed} {IO.WorldFile.LastThrownLoadException}");
		_noTiles = false;
		if (StateScene.Name == "playing") { StatePlay.Play(Dir, player.Player, Write); return; }
		if (StateScene.Name == "living") { StateLife.Play(Dir, player.Player, Write); return; }
		Write();
		// Without the achievements and the map, which a server does not have.
		typeof(Player).GetMethod("InternalSavePlayerFile", BindingFlags.Static | BindingFlags.NonPublic).Invoke(null, new object[] { player });
		time.Restart();
		IO.WorldFile.SaveWorld();
		Console.WriteLine($"[STATE] save: {time.ElapsedMilliseconds} ms");
	}

	private static bool Outside(Type t)
	{
		if (_outside.TryGetValue(t, out bool r)) return r;
		if (t.IsArray) return _outside[t] = Outside(t.GetElementType());
		string n = (t.IsGenericType ? t.GetGenericTypeDefinition().FullName.Split('`')[0] : t.FullName ?? "").Replace('+', '.');
		bool Match(string rule) => rule.EndsWith(".") ? n.StartsWith(rule) : n == rule || n.StartsWith(rule + ".");
		return _outside[t] = !t.IsEnum && (_out.Any(Match) && !_in.Any(Match));
	}

	private static List<FieldInfo> Roots()
	{
		var r = new List<FieldInfo>();
		foreach (Type t in typeof(Main).Assembly.GetTypes().Where(t => !t.ContainsGenericParameters && !t.IsEnum && !t.IsInterface && !typeof(Delegate).IsAssignableFrom(t)
			&& !t.FullName.Contains('<') && !Outside(t)).OrderBy(t => t.FullName, StringComparer.Ordinal))
			foreach (FieldInfo f in t.GetFields(BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly))
				if (!f.IsLiteral && !f.Name.StartsWith("CS$") && !f.Name.StartsWith("__")) r.Add(f);
		return r;
	}

	private static FieldInfo[] FieldsOf(Type t)
	{
		if (_fields.TryGetValue(t, out var r)) return r;
		var l = new List<FieldInfo>();
		for (Type b = t; b != null && b != typeof(object) && b != typeof(ValueType); b = b.BaseType)
			l.AddRange(b.GetFields(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly));
		l.RemoveAll(f => f.Name is "PortPlayerId" or "PortBankOwner" or "__tileGridBinding");
		// The host has properties in place of vanilla's fields (rewriter modes for chests, items and entities): the state is what they say, under
		// vanilla's name. A chest's contents can live on the native side.
		foreach (FieldInfo f in l.Where(f => f.DeclaringType == typeof(Chest) || f.DeclaringType == typeof(Item) || f.DeclaringType == typeof(Entity)))
			if (f.DeclaringType.GetProperty(f.Name == "itemArr" ? "item" : f.Name[0] == '_' ? f.Name.Substring(1) : f.Name, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly) is PropertyInfo p && p.PropertyType == f.FieldType) _over[f] = p;
		_names[t] = l.Select(f => Encoding.UTF8.GetBytes(_over.TryGetValue(f, out var p) ? p.Name : FieldName(f))).ToArray();
		return _fields[t] = l.ToArray();
	}

	// An auto property's field `<Name>k__BackingField` is written as `Name`.
	private static string FieldName(FieldInfo f) => f.Name[0] == '<' ? f.Name.Substring(1, f.Name.IndexOf('>') - 1) : f.Name;

	private static void Str(BinaryWriter w, string s) { byte[] b = Encoding.UTF8.GetBytes(s); w.Write(b.Length); w.Write(b); }

	private static byte Tag(Type t)
	{
		if (t.IsEnum) t = Enum.GetUnderlyingType(t);
		switch (Type.GetTypeCode(t))
		{
			case TypeCode.Boolean: return 1; case TypeCode.Byte: return 2; case TypeCode.SByte: return 3; case TypeCode.Int16: return 4;
			case TypeCode.UInt16: return 5; case TypeCode.Int32: return 6; case TypeCode.UInt32: return 7; case TypeCode.Int64: return 8;
			case TypeCode.UInt64: return 9; case TypeCode.Single: return 10; case TypeCode.Double: return 11; case TypeCode.Char: return 12;
		}
		return 0;
	}

	private static void Prim(BinaryWriter w, object v, byte tag)
	{
		switch (tag)
		{
			case 1: w.Write((byte)((bool)v ? 1 : 0)); break; case 2: w.Write(Convert.ToByte(v)); break; case 3: w.Write(Convert.ToSByte(v)); break;
			case 4: w.Write(Convert.ToInt16(v)); break; case 5: w.Write(Convert.ToUInt16(v)); break; case 6: w.Write(Convert.ToInt32(v)); break;
			case 7: w.Write(Convert.ToUInt32(v)); break; case 8: w.Write(Convert.ToInt64(v)); break; case 9: w.Write(Convert.ToUInt64(v)); break;
			case 10: w.Write((float)v); break; case 11: w.Write((double)v); break; case 12: w.Write((ushort)(char)v); break;
		}
	}

	private static byte Collection(Type t)
	{
		if (!t.IsGenericType) return 0;
		Type d = t.GetGenericTypeDefinition();
		return d == typeof(List<>) ? (byte)3 : d == typeof(HashSet<>) ? (byte)4 : d == typeof(Dictionary<,>) || d == typeof(System.Collections.Concurrent.ConcurrentDictionary<,>) ? (byte)5 : d == typeof(Queue<>) ? (byte)6 : (byte)0;
	}

	private static void Value(BinaryWriter w, object v)
	{
		if (v == null) { w.Write((byte)0); return; }
		Type t = v.GetType();
		byte tag = Tag(t);
		if (tag != 0) { w.Write(tag); Prim(w, v, tag); return; }
		if (v is string s) { w.Write((byte)13); Str(w, s); return; }
		if (v is Terraria.Localization.LocalizedText lt) { w.Write((byte)13); Str(w, lt.Key); return; }
		// A delegate is written as the name of its method.
		if (v is Delegate d) { w.Write((byte)13); Str(w, (d.Method.DeclaringType?.Name ?? "") + "." + d.Method.Name); return; }
		// A player slot nobody plays in holds nothing but fresh objects, a thousand items each (the start states have the first and the last of them); The last slot is the game's own: kites fly from its hand.
		// the tiles have their own place.
		bool closed = Outside(t) || v is Player { active: false } p && p.whoAmI is >= 0 and < 256 && ReferenceEquals(Main.player[p.whoAmI], p) && !(p.whoAmI == 255 || _noTiles && p.whoAmI == 0) || v is Tile || v is Tile[,] || v is Pointer;
		if (!closed && t.IsValueType && !(v is IntPtr) && !(v is UIntPtr)) { w.Write((byte)15); Str(w, t.FullName); Fields(w, v, t); return; }
		if (!closed && (t.IsArray || Collection(t) != 0 || t.Assembly == typeof(Main).Assembly))
		{
			if (!_ids.TryGetValue(v, out int id)) _ids[v] = id = _ids.Count + 1;
			w.Write((byte)14);
			w.Write(id);
			if (_visited.Add(id)) _queue.Enqueue(v);
			return;
		}
		w.Write((byte)16);
		Str(w, t.FullName);
	}

	private static void Fields(BinaryWriter w, object v, Type t)
	{
		FieldInfo[] fs = FieldsOf(t);
		byte[][] names = _names[t];
		w.Write(fs.Length);
		for (int i = 0; i < fs.Length; i++) { w.Write(names[i].Length); w.Write(names[i]); if (fs[i].FieldType.IsPointer) w.Write((byte)0); else Value(w, _over.TryGetValue(fs[i], out var p) ? p.GetValue(v) : fs[i].GetValue(v)); }
	}

	private static void Object(BinaryWriter w, object v)
	{
		Type t = v.GetType();
		if (v is Array a)
		{
			byte tag = Tag(t.GetElementType());
			w.Write((byte)2);
			w.Write(tag);
			w.Write(a.Rank);
			for (int i = 0; i < a.Rank; i++) w.Write(a.GetLength(i));
			if (tag != 0 && t.GetElementType().IsEnum && a.Rank == 1)
			{
				// Mono copies no enums.
				Type under = Enum.GetUnderlyingType(t.GetElementType()); Array plain = Array.CreateInstance(under, a.Length);
				for (int i = 0; i < a.Length; i++) plain.SetValue(Convert.ChangeType(a.GetValue(i), under), i);
				a = plain;
			}
			if (tag != 0) { var raw = new byte[Buffer.ByteLength(a)]; Buffer.BlockCopy(a, 0, raw, 0, raw.Length); w.Write(raw); }
			else foreach (object x in a) Value(w, x);
			return;
		}
		byte c = Collection(t);
		if (c == 5)
		{
			var es = new List<DictionaryEntry>();
			IDictionaryEnumerator e = ((IDictionary)v).GetEnumerator();
			while (e.MoveNext()) es.Add(e.Entry);
			w.Write(c); w.Write(es.Count);
			foreach (DictionaryEntry x in es) { Value(w, x.Key); Value(w, x.Value); }
			return;
		}
		if (c != 0) { var l = ((IEnumerable)v).Cast<object>().ToList(); w.Write(c); w.Write(l.Count); foreach (object x in l) Value(w, x); return; }
		w.Write((byte)1);
		Str(w, t.FullName);
		Fields(w, v, t);
	}

	private static ulong Hash(byte[] b, int n)
	{
		ulong h = 14695981039346656037UL;
		int i = 0;
		for (; i + 8 <= n; i += 8) { h = (h ^ BitConverter.ToUInt64(b, i)) * 1099511628211UL; h ^= h >> 29; }
		for (; i < n; i++) h = (h ^ b[i]) * 1099511628211UL;
		return h ^ (ulong)n;
	}

	private static void Write()
	{
		var time = System.Diagnostics.Stopwatch.StartNew();
		Directory.CreateDirectory(Dir);
		_visited = new HashSet<int>();
		_queue = new Queue<object>();
		var m = new MemoryStream(1 << 16);
		var b = new BinaryWriter(m);
		string path = Path.Combine(Dir, "state_" + _state.ToString("000") + ".bin");
		using (var file = new BufferedStream(File.Create(path + ".tmp"), 1 << 20))
		{
			var w = new BinaryWriter(file);
			w.Write(Encoding.ASCII.GetBytes("TRSWGEN1"));
			Str(w, "tick " + _tick);
			int statics = 0, objects = 0;
			long at = w.BaseStream.Position;
			w.Write(0);
			// Of `Main.instance` only these are part of the state.
			var held = Main.instance == null ? Enumerable.Empty<FieldInfo>() : new[] { "ChumBucketProjectileHelper", "SpelunkerProjectileHelper", "shop", "_achievements" }.Select(n => typeof(Main).GetField(n, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic));
			foreach (FieldInfo f in Roots().Concat(held))
			{
				m.SetLength(0);
				if (f.FieldType.IsPointer) continue;
				Value(b, f.GetValue(f.IsStatic ? null : Main.instance));
				string name = f.DeclaringType.FullName + (f.IsStatic ? "." : ".instance.") + FieldName(f);
				ulong h = Hash(m.GetBuffer(), (int)m.Length);
				if (_statics.TryGetValue(name, out ulong old) && old == h) continue;
				_statics[name] = h;
				Str(w, name); w.Write((int)m.Length); w.Write(m.GetBuffer(), 0, (int)m.Length);
				statics++;
			}
			Count(w, at, statics);
			at = w.BaseStream.Position;
			w.Write(0);
			while (_queue.Count > 0)
			{
				object o = _queue.Dequeue();
				int id = _ids[o];
				m.SetLength(0);
				Object(b, o);
				ulong h = Hash(m.GetBuffer(), (int)m.Length);
				if (_objects.TryGetValue(id, out ulong old) && old == h) continue;
				_objects[id] = h;
				w.Write(id); w.Write((int)m.Length); w.Write(m.GetBuffer(), 0, (int)m.Length);
				objects++;
			}
			Count(w, at, objects);
			Tiles(w);
			w.Flush();
			Console.WriteLine($"[STATE] tick {_tick}: {statics} static fields, {objects} objects, {file.Length >> 20} MB, {time.ElapsedMilliseconds} ms");
		}
		File.Delete(path);
		File.Move(path + ".tmp", path);
		_state++;
	}

	private static void Count(BinaryWriter w, long at, int n)
	{
		long end = w.BaseStream.Position;
		w.BaseStream.Position = at; w.Write(n);
		w.BaseStream.Position = end;
	}

	// The columns that changed, as in WorldGenDump: x, byte length, then runs of equal tiles, each a count (u16) and the tile's 14 bytes.
	private static void Tiles(BinaryWriter w)
	{
		int width = _noTiles ? 0 : Main.maxTilesX, height = _noTiles ? 0 : Main.maxTilesY;
		w.Write(width);
		w.Write(height);
		if (_columns == null || _columns.Length != width) _columns = new ulong[width];
		var made = new byte[width][];
		System.Threading.Tasks.Parallel.For(0, width, x =>
		{
			byte[] c = Column(x, height);
			ulong h = Hash(c, c.Length);
			if (h != _columns[x]) { _columns[x] = h; made[x] = c; }
		});
		w.Write(made.Count(c => c != null));
		for (int x = 0; x < width; x++) if (made[x] != null) { w.Write(x); w.Write(made[x].Length); w.Write(made[x]); }
	}

	private static readonly Tile Empty = new Tile { type = 65535, wall = 65535 };

	private static byte[] Column(int x, int height)
	{
		var m = new MemoryStream(4096);
		var w = new BinaryWriter(m);
		Tile p = null;
		int run = 0;
		for (int y = 0; y <= height; y++)
		{
			Tile t = y == height ? null : Main.tile[x, y] ?? Empty;
			if (t != null && run > 0 && run < 65535 && t.type == p.type && t.wall == p.wall && t.liquid == p.liquid && t.sTileHeader == p.sTileHeader && t.bTileHeader == p.bTileHeader
				&& t.bTileHeader2 == p.bTileHeader2 && t.bTileHeader3 == p.bTileHeader3 && t.frameX == p.frameX && t.frameY == p.frameY) { run++; continue; }
			if (run > 0)
			{
				w.Write((ushort)run); w.Write(p.type); w.Write(p.wall); w.Write(p.liquid); w.Write(p.sTileHeader); w.Write(p.bTileHeader); w.Write(p.bTileHeader2); w.Write(p.bTileHeader3);
				w.Write(p.frameX); w.Write(p.frameY);
			}
			p = t;
			run = 1;
		}
		return m.ToArray();
	}
}
