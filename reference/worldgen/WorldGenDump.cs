// Plan 74, 15-0: the state of vanilla's world generator after every pass, for the native port's checks (tools/worldgen-dump.sh).
// A program of its own that starts the ORIGINAL TerrariaServer.exe, unpatched. The game's public hook for the generator's configuration runs on
// the generating thread before anything else happens; there Hook runs the whole generation itself with a controller that wraps every pass, writes
// the manifest (each pass's random fingerprint and the world hash) and ends the process.
//
// One file per state: state_000.bin before the first pass, state_NNN.bin after pass NNN. A file holds every tile, and the static fields and
// objects that changed since the last file. Objects keep one number for the whole run, so shared references stay visible.
// The reader is rust/crates/trs_worldgen/src/dump.rs; keep the two in step.
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.WorldBuilding;

namespace Terraria.PortDiag
{
	public static class WorldGenDump
	{
		static readonly string Dir = Environment.GetEnvironmentVariable("WORLDGEN_DUMP");
		static readonly string Calls = Environment.GetEnvironmentVariable("WORLDGEN_CALLS");
		static int _state, _last, _skip;
		static byte[][] _columns;
		static List<FieldInfo> _roots;
		// Where the NPCs stand: nothing is placed on them.
		static readonly Rectangle[] npc = new Rectangle[200];
		static readonly Dictionary<string, byte[]> _statics = new Dictionary<string, byte[]>();
		static readonly Dictionary<object, int> _ids = new Dictionary<object, int>(new ByRef());
		static readonly Dictionary<int, byte[]> _objects = new Dictionary<int, byte[]>();
		static readonly Dictionary<Type, FieldInfo[]> _fields = new Dictionary<Type, FieldInfo[]>();
		static HashSet<int> _visited;
		static Queue<object> _queue;

		sealed class ByRef : IEqualityComparer<object>
		{
			bool IEqualityComparer<object>.Equals(object a, object b) { return ReferenceEquals(a, b); }
			int IEqualityComparer<object>.GetHashCode(object o) { return RuntimeHelpers.GetHashCode(o); }
		}

		[STAThread]
		public static void Main(string[] args)
		{
			Assembly game = Assembly.LoadFrom(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "TerrariaServer.exe"));
			Start(game, args);
		}

		static void Start(Assembly game, string[] args)
		{
			WorldGen.Hooks.OnWorldGenConfigProcess += Hook;
			game.EntryPoint.Invoke(null, new object[] { args });
		}

		static bool _inside;

		static void Hook(ref WorldGenConfiguration config)
		{
			if (_inside) return;
			_inside = true;
			int code = 1;
			try
			{
				Directory.CreateDirectory(Dir);
				// WORLDGEN_SPECIAL=skyblock,remix,...: special seeds by their name in the server's settings file.
				string special = Environment.GetEnvironmentVariable("WORLDGEN_SPECIAL");
				if (!string.IsNullOrEmpty(special))
					foreach (string n in special.Split(',')) WorldGenerationOptions.Options.First(o => o.ServerConfigName == n).Enabled = true;
				Cleared();
				if (Environment.GetEnvironmentVariable("WORLDGEN_CLEARED") != null) Environment.Exit(0);
				// WORLDGEN_SECRET=dualDungeons,...: secret seeds by the name of their field in WorldGen.SecretSeed, as if their text had been typed.
				string secret = Environment.GetEnvironmentVariable("WORLDGEN_SECRET");
				if (!string.IsNullOrEmpty(secret))
				{
					foreach (string n in secret.Split(',')) WorldGen.SecretSeed.Enable((WorldGen.SecretSeed)typeof(WorldGen.SecretSeed).GetField(n).GetValue(null), false);
					File.WriteAllText(Path.Combine(Dir, "secret.txt"), secret);
				}
				// WORLDGEN_MODE=0-3: classic, expert, master, journey.
				string mode = Environment.GetEnvironmentVariable("WORLDGEN_MODE");
				if (!string.IsNullOrEmpty(mode))
				{
					Terraria.Main.GameMode = int.Parse(mode);
					File.WriteAllText(Path.Combine(Dir, "mode.txt"), mode);
				}
				// WORLDGEN_NUMBER: the seed as a number. The text of a special seed draws another one each time.
				string number = Environment.GetEnvironmentVariable("WORLDGEN_NUMBER");
				if (!string.IsNullOrEmpty(number)) typeof(Terraria.IO.WorldFileData).GetField("_seed", BindingFlags.Instance | BindingFlags.NonPublic).SetValue(Terraria.Main.ActiveWorldFileData, int.Parse(number));
				var c = new WorldGenerator.Controller();
				c.OnPassesLoaded = Wrap;
				WorldGen.GenerateWorld(null, c);
				var m = WorldGen.Manifest.GenPassResults;
				File.WriteAllLines(Path.Combine(Dir, "manifest.txt"), m.Skip(_skip).Select((p, i) => (i + 1) + "\t" + p.Name + "\t" + (p.Skipped ? "skipped" : p.RandNext.ToString("X8")))
					.Concat(new[] { "hash\t" + m.Last().Hash.GetValueOrDefault().ToString("X8") }).ToArray());
				File.WriteAllLines(Path.Combine(Dir, "people.txt"), People().ToArray());
				// The words of the texts on signs, which the native generator knows by category and number.
				var lm = Terraria.Localization.LanguageManager.Instance;
				var cats = (Dictionary<string, List<string>>)typeof(Terraria.Localization.LanguageManager).GetField("_categoryGroupedKeys", BindingFlags.Instance | BindingFlags.NonPublic).GetValue(lm);
				File.WriteAllLines(Path.Combine(Dir, "texts.txt"), cats["Epitaph"].Select((k, i) => "Epitaph:" + i + "\t" + lm.GetTextValue("Epitaph." + k).Replace("\r", "").Replace("\n", "\\n")).ToArray());
				// world.wld: the world file vanilla writes for this world (`SaveNewWorld`), for the check of the native writer.
				Terraria.IO.WorldFile.SetTempToOngoing();
				typeof(Terraria.IO.WorldFile).GetMethod("ResetTempsToDayTime", BindingFlags.Static | BindingFlags.NonPublic).Invoke(null, null);
				using (var w = new BinaryWriter(File.Create(Path.Combine(Dir, "world.wld")))) Terraria.IO.WorldFile.SaveWorld_Version2(w);
				code = 0;
			}
			catch (Exception e) { Console.Error.WriteLine("WORLDGEN DUMP FAILED: " + e); }
			Console.Out.Flush();
			Environment.Exit(code);
		}

		// cleared.bin: the state after `clearWorld`, before `Reset`; a whole state file of its own. The run clears the world again afterwards.
		static void Cleared()
		{
			WorldGen.clearWorld();
			Write("cleared", "cleared.bin");
			_statics.Clear(); _objects.Clear(); _ids.Clear(); _columns = null; _state = 0;
		}

		sealed class Wrapped : GenPass
		{
			readonly GenPass _pass;
			public Wrapped(GenPass p) : base(p.Name, p.Weight) { _pass = p; if (!p.Enabled) Disable(); }
			protected override void ApplyPass(GenerationProgress progress, Terraria.IO.GameConfiguration configuration)
			{
				try { _pass.Apply(progress, configuration); }
				catch (Exception e) { File.AppendAllText(Path.Combine(Dir, "exceptions.txt"), Name + "\t" + e.GetType().Name + "\t" + e.Message + "\n"); throw; }
				finally { _done++; if (!_onlyEnds || _done == _last) Write(Name); }
			}
		}

		sealed class Before : GenPass
		{
			public Before() : base("before the probes", 1.0) { }
			protected override void ApplyPass(GenerationProgress progress, Terraria.IO.GameConfiguration configuration) { Write("before"); }
		}

		static void Wrap(WorldGenerator.Controller c)
		{
			List<GenPass> passes = c.Passes;
			if (Calls != null)
			{
				// The probes: the world is made as always, and only the passes behind it are written.
				_skip = passes.Count;
				passes.Add(new Before());
				passes.AddRange(Probe.All(Calls, Dir));
				passes = c.Passes.Skip(++_skip).ToList();
			}
			_last = passes.Count(p => p.Enabled);
			File.WriteAllLines(Path.Combine(Dir, "passes.txt"), passes.Select((p, i) => (i + 1) + "\t" + (p.Enabled ? 1 : 0) + "\t" + p.Weight.ToString("R", System.Globalization.CultureInfo.InvariantCulture) + "\t" + p.Name).ToArray());
			File.WriteAllText(Path.Combine(Dir, "seed.txt"), Terraria.Main.ActiveWorldFileData.Seed + "\n");
			if (Calls == null) Write("before");
			for (int i = 0; i < passes.Count; i++) c.Passes[_skip + i] = new Wrapped(passes[i]);
		}

		static bool RootType(Type t)
		{
			if (t.ContainsGenericParameters || t.IsEnum || t.IsInterface || typeof(Delegate).IsAssignableFrom(t) || t.Name.StartsWith("<")) return false;
			string n = t.FullName, ns = t.Namespace ?? "";
			if (ns.StartsWith("Terraria.WorldBuilding") || ns.StartsWith("Terraria.GameContent.Generation") || ns.StartsWith("Terraria.GameContent.Biomes") || ns == "Terraria.ID" || ns == "Terraria.ObjectData")
				return n != "Terraria.WorldBuilding.WorldGenerator" && !n.StartsWith("Terraria.WorldBuilding.WorldGenerator+");
			foreach (string s in new[] { "Terraria.WorldGen", "Terraria.Main", "Terraria.Liquid", "Terraria.LiquidBuffer", "Terraria.Framing", "Terraria.Minecart", "Terraria.Chest", "Terraria.Sign", "Terraria.Wiring", "Terraria.Tile", "Terraria.DataStructures.TileEntity",
				"Terraria.TileObject", "Terraria.DataStructures.TileObjectPreviewData", "Terraria.DataStructures.GameDifficultyLevel", "Terraria.DataStructures.Point16", "Terraria.GameContent.PressurePlateHelper", "Terraria.GameContent.ExtraSpawnPointManager", "Terraria.GameContent.Events.BirthdayParty", "Terraria.NPC", "Terraria.GameContent.Prefixes.PrefixLegacy", "Terraria.GameContent.UnbreakableWallScan" })
				if (n == s || (n.StartsWith(s + "+") && s != "Terraria.Main" && s != "Terraria.NPC")) return true;
			return false;
		}

		static bool Walkable(Type t)
		{
			string ns = t.Namespace ?? "", n = t.FullName ?? "";
			if (typeof(Delegate).IsAssignableFrom(t) || n.StartsWith("Terraria.WorldBuilding.WorldGenerator") || n.Contains("GenerationProgress")) return false;
			return ns.StartsWith("Terraria.WorldBuilding") || ns.StartsWith("Terraria.GameContent.Generation") || ns.StartsWith("Terraria.GameContent.Biomes") || ns == "Terraria.ObjectData" || ns == "Terraria.Modules"
				|| ns == "Terraria.DataStructures" || n == "Terraria.GameContent.TreeTopsInfo" || n.StartsWith("Terraria.GameContent.TreeTopsInfo+") || ns == "Terraria.GameContent.Tile_Entities" || ns == "Terraria.Enums" || n.StartsWith("Terraria.WorldGen+") || t.Name.StartsWith("BackgroundVariant") || n == "Terraria.Chest" || n == "Terraria.Sign" || n == "Terraria.Item" || n == "Terraria.Utilities.UnifiedRandom";
		}

		// Main holds the whole engine: only plain values, arrays of plain values, chests and signs.
		static bool MainField(FieldInfo f)
		{
			Type t = f.FieldType;
			if (f.Name == "tile") return false;
			if (f.Name == "rand" || f.Name == "anglerWhoFinishedToday") return true;
			while (t.IsArray) t = t.GetElementType();
			return Plain(t) || (t.IsValueType && !t.IsGenericType) || Nullable.GetUnderlyingType(t) != null || t == typeof(Chest) || t == typeof(Sign) || t.Name == "BackgroundVariantSet";
		}

		static bool Plain(Type t) { return t.IsPrimitive || t.IsEnum || t == typeof(string); }

		static List<FieldInfo> Roots()
		{
			var r = new List<FieldInfo>();
			foreach (Type t in typeof(Terraria.Main).Assembly.GetTypes().Where(RootType).OrderBy(t => t.FullName, StringComparer.Ordinal))
				foreach (FieldInfo f in t.GetFields(BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly))
				{
					if (f.IsLiteral || typeof(Delegate).IsAssignableFrom(f.FieldType) || f.Name.StartsWith("CS$")) continue;
					if ((t == typeof(Terraria.Main) || t == typeof(Terraria.NPC)) && !MainField(f)) continue;
					r.Add(f);
				}
			return r;
		}

		static FieldInfo[] FieldsOf(Type t)
		{
			FieldInfo[] r;
			if (_fields.TryGetValue(t, out r)) return r;
			var l = new List<FieldInfo>();
			for (Type b = t; b != null && b != typeof(object) && b != typeof(ValueType); b = b.BaseType)
				l.AddRange(b.GetFields(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly));
			return _fields[t] = l.ToArray();
		}

		static string FieldName(FieldInfo f)
		{
			// An auto property's field `<Name>k__BackingField` is written as `Name`.
			return f.Name[0] == '<' ? f.Name.Substring(1, f.Name.IndexOf('>') - 1) : f.Name;
		}

		static void Str(BinaryWriter w, string s) { byte[] b = Encoding.UTF8.GetBytes(s); w.Write(b.Length); w.Write(b); }

		static byte Tag(Type t)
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

		static void Prim(BinaryWriter w, object v, byte tag)
		{
			switch (tag)
			{
				case 1: w.Write((byte)((bool)v ? 1 : 0)); break; case 2: w.Write(Convert.ToByte(v)); break; case 3: w.Write(Convert.ToSByte(v)); break;
				case 4: w.Write(Convert.ToInt16(v)); break; case 5: w.Write(Convert.ToUInt16(v)); break; case 6: w.Write(Convert.ToInt32(v)); break;
				case 7: w.Write(Convert.ToUInt32(v)); break; case 8: w.Write(Convert.ToInt64(v)); break; case 9: w.Write(Convert.ToUInt64(v)); break;
				case 10: w.Write((float)v); break; case 11: w.Write((double)v); break; case 12: w.Write((ushort)(char)v); break;
			}
		}

		static void Value(BinaryWriter w, object v)
		{
			if (v == null) { w.Write((byte)0); return; }
			Type t = v.GetType();
			byte tag = Tag(t);
			if (tag != 0) { w.Write(tag); Prim(w, v, tag); return; }
			if (t == typeof(string)) { w.Write((byte)13); Str(w, (string)v); return; }
			// A delegate is written as the name of its method.
			if (v is Delegate) { w.Write((byte)13); Str(w, ((Delegate)v).Method.DeclaringType.Name + "." + ((Delegate)v).Method.Name); return; }
			if (t.IsValueType && !(v is IntPtr) && !(v is UIntPtr))
			{
				w.Write((byte)15);
				Str(w, t.FullName);
				Fields(w, v, t);
				return;
			}
			if (t.IsArray || Collection(t) != 0 || Walkable(t))
			{
				int id;
				if (!_ids.TryGetValue(v, out id)) _ids[v] = id = _ids.Count + 1;
				w.Write((byte)14);
				w.Write(id);
				if (_visited.Add(id)) _queue.Enqueue(v);
				return;
			}
			w.Write((byte)16);
			Str(w, t.FullName);
		}

		static void Fields(BinaryWriter w, object v, Type t)
		{
			FieldInfo[] fs = FieldsOf(t);
			w.Write(fs.Length);
			foreach (FieldInfo f in fs) { Str(w, FieldName(f)); Value(w, f.GetValue(v)); }
		}

		static byte Collection(Type t)
		{
			if (!t.IsGenericType) return 0;
			Type d = t.GetGenericTypeDefinition();
			if (d == typeof(List<>)) return 3;
			if (d == typeof(HashSet<>)) return 4;
			if (d == typeof(Dictionary<,>)) return 5;
			if (d == typeof(Queue<>)) return 6;
			return 0;
		}

		static void Object(BinaryWriter w, object v)
		{
			Type t = v.GetType();
			if (t.IsArray)
			{
				var a = (Array)v;
				Type e = t.GetElementType();
				byte tag = Tag(e);
				w.Write((byte)2);
				w.Write(tag);
				w.Write(a.Rank);
				for (int i = 0; i < a.Rank; i++) w.Write(a.GetLength(i));
				if (tag != 0)
				{
					var raw = new byte[Buffer.ByteLength(a)];
					Buffer.BlockCopy(a, 0, raw, 0, raw.Length);
					w.Write(raw);
				}
				else foreach (object x in a) Value(w, x);
				return;
			}
			byte c = Collection(t);
			if (c != 0)
			{
				w.Write(c);
				w.Write(((ICollection)(c == 4 || c == 6 ? new ArrayList(((IEnumerable)v).Cast<object>().ToArray()) : v)).Count);
				if (c == 5) foreach (DictionaryEntry x in Entries((IDictionary)v)) { Value(w, x.Key); Value(w, x.Value); }
				else foreach (object x in (IEnumerable)v) Value(w, x);
				return;
			}
			w.Write((byte)1);
			Str(w, t.FullName);
			Fields(w, v, t);
		}

		static IEnumerable<DictionaryEntry> Entries(IDictionary d)
		{
			IDictionaryEnumerator e = d.GetEnumerator();
			while (e.MoveNext()) yield return e.Entry;
		}

		static bool Table(Type t) { return t.Namespace == "Terraria.ID" || t.Namespace == "Terraria.ObjectData"; }

		static bool Changed(byte[] now, byte[] old)
		{
			if (old == null || old.Length != now.Length) return true;
			for (int i = 0; i < now.Length; i++) if (now[i] != old[i]) return true;
			return false;
		}

		static byte[] Bytes(Action<BinaryWriter> f)
		{
			var m = new MemoryStream();
			f(new BinaryWriter(m));
			return m.ToArray();
		}

		// people.txt: who lives in the new world, one line per NPC (slot, kind, variation, homeless, home, name), then the number of names per category.
		// A name is written as every place of the language files that has this text: `<category>.<key>` and `<category>:<index>`.
		static IEnumerable<string> People()
		{
			var lm = Terraria.Localization.LanguageManager.Instance;
			var cats = (Dictionary<string, List<string>>)typeof(Terraria.Localization.LanguageManager).GetField("_categoryGroupedKeys", BindingFlags.Instance | BindingFlags.NonPublic).GetValue(lm);
			var names = cats.Where(c => c.Key.Contains("Names")).OrderBy(c => c.Key, StringComparer.Ordinal).ToList();
			for (int i = 0; i < Terraria.Main.npc.Length; i++)
			{
				NPC n = Terraria.Main.npc[i];
				if (n == null || !n.active) continue;
				string name = n.HasGivenName ? n.GivenName : "";
				var at = names.SelectMany(c => c.Value.Select((k, x) => new { c = c.Key, k, x })).Where(e => lm.GetTextValue(e.c + "." + e.k) == name).SelectMany(e => new[] { e.c + "." + e.k, e.c + ":" + e.x });
				yield return string.Join("\t", "person", i, n.type, n.townNpcVariationIndex, n.homeless ? 1 : 0, n.homeTileX, n.homeTileY, string.Join("|", new[] { name }.Concat(at)));
			}
			foreach (var c in names) yield return "names\t" + c.Key + "\t" + c.Value.Count;
		}

		// WORLDGEN_ENDS=1: only the state before the first pass and the finished world.
		static readonly bool _onlyEnds = Environment.GetEnvironmentVariable("WORLDGEN_ENDS") != null;
		static int _done;
		static readonly bool _onlyPeople = Environment.GetEnvironmentVariable("WORLDGEN_PEOPLE") != null;

		static void Write(string pass, string file = null)
		{
			// WORLDGEN_PEOPLE=1: no states, only people.txt.
			if (_onlyPeople) return;
			if (_roots == null) { _roots = Roots(); _roots.Add(typeof(WorldGenDump).GetField("npc", BindingFlags.Static | BindingFlags.NonPublic)); }
			for (int i = 0; i < npc.Length; i++)
			{
				NPC n = Terraria.Main.npc[i];
				npc[i] = n == null || !n.active ? default(Rectangle) : new Rectangle((int)n.position.X, (int)n.position.Y, n.width, n.height);
			}
			_visited = new HashSet<int>();
			_queue = new Queue<object>();
			var statics = new List<KeyValuePair<string, byte[]>>();
			var objects = new List<KeyValuePair<int, byte[]>>();
			foreach (FieldInfo f in _roots)
			{
				// The content tables are read at the start and at the end only; a table a pass changed would show in the last state.
				if (Table(f.DeclaringType) && _state != 0 && _state != _last && !_onlyEnds) continue;
				string name = f.DeclaringType.FullName + "." + FieldName(f);
				byte[] b = Bytes(w => Value(w, f.GetValue(null)));
				byte[] old;
				_statics.TryGetValue(name, out old);
				if (Changed(b, old)) { _statics[name] = b; statics.Add(new KeyValuePair<string, byte[]>(name, b)); }
			}
			while (_queue.Count > 0)
			{
				object o = _queue.Dequeue();
				int id = _ids[o];
				byte[] b = Bytes(w => Object(w, o));
				byte[] old;
				_objects.TryGetValue(id, out old);
				if (Changed(b, old)) { _objects[id] = b; objects.Add(new KeyValuePair<int, byte[]>(id, b)); }
			}
			string path = Path.Combine(Dir, file ?? "state_" + _state.ToString("000") + ".bin");
			using (var w = new BinaryWriter(new BufferedStream(File.Create(path + ".tmp"), 1 << 20)))
			{
				w.Write(Encoding.ASCII.GetBytes("TRSWGEN1"));
				Str(w, pass);
				w.Write(statics.Count);
				foreach (var s in statics) { Str(w, s.Key); w.Write(s.Value.Length); w.Write(s.Value); }
				w.Write(objects.Count);
				foreach (var o in objects) { w.Write(o.Key); w.Write(o.Value.Length); w.Write(o.Value); }
				Tiles(w);
			}
			File.Delete(path);
			File.Move(path + ".tmp", path);
			_state++;
		}

		// The columns that changed since the last file, each: x, byte length, then runs of equal tiles, each a count (u16) and the tile's 14 bytes.
		// A null tile has type 65535 and wall 65535.
		static void Tiles(BinaryWriter w)
		{
			int width = Terraria.Main.maxTilesX, height = Terraria.Main.maxTilesY;
			w.Write(width);
			w.Write(height);
			if (_columns == null || _columns.Length != width) _columns = new byte[width][];
			var changed = new bool[width];
			System.Threading.Tasks.Parallel.For(0, width, x =>
			{
				byte[] c = Column(x, height);
				if (Changed(c, _columns[x])) { _columns[x] = c; changed[x] = true; }
			});
			w.Write(changed.Count(b => b));
			for (int x = 0; x < width; x++)
				if (changed[x]) { w.Write(x); w.Write(_columns[x].Length); w.Write(_columns[x]); }
		}

		static readonly Tile Empty = new Tile { type = 65535, wall = 65535 };

		static byte[] Column(int x, int height)
		{
			var m = new MemoryStream(4096);
			var w = new BinaryWriter(m);
			Tile p = null;
			int run = 0;
			for (int y = 0; y < height; y++)
			{
				Tile t = Terraria.Main.tile[x, y] ?? Empty;
				if (run > 0 && run < 65535 && t.type == p.type && t.wall == p.wall && t.liquid == p.liquid && t.sTileHeader == p.sTileHeader && t.bTileHeader == p.bTileHeader
					&& t.bTileHeader2 == p.bTileHeader2 && t.bTileHeader3 == p.bTileHeader3 && t.frameX == p.frameX && t.frameY == p.frameY) { run++; continue; }
				if (run > 0) Run(w, p, run);
				p = t;
				run = 1;
			}
			Run(w, p, run);
			return m.ToArray();
		}

		static void Run(BinaryWriter w, Tile t, int n)
		{
			w.Write((ushort)n); w.Write(t.type); w.Write(t.wall); w.Write(t.liquid); w.Write(t.sTileHeader); w.Write(t.bTileHeader); w.Write(t.bTileHeader2); w.Write(t.bTileHeader3);
			w.Write(t.frameX); w.Write(t.frameY);
		}
	}
}
