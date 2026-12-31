// Our own writing: what mods that are tools (menus that hand out items, call NPCs, move the player) ask for beside windows: files of settings, the mouse,
// projectiles, dust, blows, and lists with two directions. Files are texts kept with the character; the mod reaches no file of the computer.
using System; using System.Collections; using System.Collections.Generic; using Microsoft.Xna.Framework; using Microsoft.Xna.Framework.Graphics; using Terraria; using Terraria.ModLoader; using Terraria.ModLoader.Config; using YamlDotNet.Serialization;

namespace Core
{
	/// `T[,]`: the translator puts this in its place.
	interface IGrid { int Long(int way); }
	class Grid<T> : IGrid { readonly T[] all; readonly int w, h; public Grid(int a, int b) { if (a < 0 || b < 0) throw new ArgumentOutOfRangeException("size"); w = a; h = b; all = new T[a * b]; } int At(int x, int y) => x < 0 || y < 0 || x >= w || y >= h ? throw new ArgumentOutOfRangeException("index") : x * h + y; public T Get(int x, int y) => all[At(x, y)]; public void Set(int x, int y, T v) => all[At(x, y)] = v; public ref T Address(int x, int y) => ref all[At(x, y)]; public int Long(int way) => way == 0 ? w : h; public int Length => w * h; }

	static class Kept
	{
		static string Name(string path) { int a = path.LastIndexOf("/"), b = path.LastIndexOf("\\"); return "file_" + G.Snake(path.Substring(Math.Max(a, b) + 1).Replace(".", "_")); }
		public static string Read(string path) { string s = G.Kept(Main.myPlayer, Name(path)); return string.IsNullOrEmpty(s) ? null : s; } public static void Write(string path, string s) => G.Keep(Main.myPlayer, Name(path), s ?? "");
		public static string Must(string path) => Read(path) ?? throw new InvalidOperationException("there is no file " + path);
	}
	[Has("System.IO.File")] static class Files { public static bool Exists(string p) => Kept.Read(p) != null; public static string ReadAllText(string p) => Kept.Must(p); public static void WriteAllText(string p, string s) => Kept.Write(p, s); public static string[] ReadAllLines(string p) => Kept.Must(p).Split('\n'); public static void WriteAllLines(string p, string[] all) => Kept.Write(p, string.Join("\n", all)); public static void WriteAllLines(string p, IEnumerable<string> all) => Kept.Write(p, string.Join("\n", all)); public static void Delete(string p) => Kept.Write(p, ""); public static System.IO.FileStream Create(string p) => (System.IO.FileStream)(object)new Flow1(p, true); public static System.IO.FileStream OpenRead(string p) => (System.IO.FileStream)(object)new Flow1(p, false); }
	[Has("System.IO.Directory")] static class Folders { public static System.IO.DirectoryInfo CreateDirectory(string p) => null; public static bool Exists(string p) => true; }
	[Is("System.IO.Path")] static class Paths { public static readonly char DirectorySeparatorChar = '/'; public static string Combine(string a, string b) => a + "/" + b; public static string Combine(string a, string b, string c) => a + "/" + b + "/" + c; public static string Combine(params string[] all) => string.Join("/", all); public static string GetFileName(string p) => p.Substring(p.LastIndexOf("/") + 1); }
	[Is("System.IO.TextReader")] abstract class Reads0 : IDisposable { public abstract string ReadToEnd(); public abstract string ReadLine(); public void Dispose() { } public virtual void Close() { } }
	[Is("System.IO.StreamReader")] class Reads2 : Reads0 { string s; public Reads2(string path) { s = Kept.Must(path); } public Reads2(System.IO.Stream f) { s = N.Utf8(((Flow)(object)f).All); } public override string ReadToEnd() { var x = s; s = null; return x ?? ""; } public override string ReadLine() { if (s == null) return null; int n = s.IndexOf("\n"); string x = n < 0 ? s : s.Substring(0, n); s = n < 0 ? null : s.Substring(n + 1); return x; } }
	/// Only its text: nothing is asked of the net.
	[Is("System.Uri")] class Address { readonly string s; public Address(string t) { s = t; } public string OriginalString => s; public string AbsoluteUri => s; public override string ToString() => s; }
	[Has("System.Console")] static class Says { public static void WriteLine() { } public static void WriteLine(string s) { } public static void WriteLine(object o) { } public static void Write(string s) { } public static void ResetColor() { } public static ConsoleColor get_ForegroundColor() => ConsoleColor.Gray; public static ConsoleColor get_BackgroundColor() => ConsoleColor.Black; public static void set_ForegroundColor(ConsoleColor c) { } public static void set_BackgroundColor(ConsoleColor c) { } }
	[Has("System.HashCode")] static class Hashes { public static int Combine<A, B>(A a, B b) => (a?.GetHashCode() ?? 0) * 397 ^ (b?.GetHashCode() ?? 0); public static int Combine<A, B, C>(A a, B b, C c) => Combine(Combine(a, b), c); }
}

// ---- JSON, as much as settings use

namespace Newtonsoft.Json
{
	public enum Formatting { None, Indented } public enum DefaultValueHandling { Include, Ignore, Populate, IgnoreAndPopulate } public enum ObjectCreationHandling { Auto, Reuse, Replace } public enum NullValueHandling { Include, Ignore } public class JsonIgnoreAttribute : Attribute { }
	public class JsonSerializerSettings { public Formatting Formatting { get; set; } public DefaultValueHandling DefaultValueHandling { get; set; } public ObjectCreationHandling ObjectCreationHandling { get; set; } public NullValueHandling NullValueHandling { get; set; } }
	/// Classes of the mod that are read from such a text somewhere (`[Reads]`), lists, numbers and texts, and things of the game by their names.
	public static class JsonConvert
	{
		[Reads] public static T DeserializeObject<T>(string s) => Go<T>(((Core.Kind)(object)typeof(T)).Id, s); [Reads] public static T DeserializeObject<T>(string s, JsonSerializerSettings how) => Go<T>(((Core.Kind)(object)typeof(T)).Id, s); static T Go<T>(int type, string s) { object v = new From(s).Value(type); return v == null ? default : (T)v; }
		public static string SerializeObject(object o) { var b = new System.Text.StringBuilder(); To(b, o); return b.ToString(); } public static string SerializeObject(object o, JsonSerializerSettings how) => SerializeObject(o); public static string SerializeObject(object o, Formatting how) => SerializeObject(o);
		static void Said(System.Text.StringBuilder b, string s) => b.Append("\"" + s.Replace("\\", "\\\\").Replace("\"", "\\\"").Replace("\n", "\\n") + "\"");
		static void To(System.Text.StringBuilder b, object o)
		{
			switch (o) { case null: b.Append("null"); return; case string s: Said(b, s); return; case bool v: b.Append(v ? "true" : "false"); return; case EntityDefinition e: Said(b, e.ToString()); return; case int or float or double or long: b.Append(o.ToString()); return; }
			int type = N.TypeOf(o), k = N.ShapeKind(type); if (k is 6 or 8) { b.Append("["); int n = 0; foreach (object x in (IEnumerable)Seen(o, k)) { if (n++ > 0) b.Append(","); To(b, x); } b.Append("]"); return; } if (k != 0) throw new NotSupportedException("this is not written as JSON: " + N.TypeName(type));
			b.Append("{"); int all = 0; for (int i = 0; i < N.FieldCount(type); i++) { string f = N.FieldName(type, i); if (f.StartsWith(">") || N.FieldType(type, i) < 0) continue; if (all++ > 0) b.Append(","); Said(b, f.StartsWith("<") ? f.Substring(1) : f); b.Append(":"); To(b, N.GetField(o, i)); } b.Append("}");
		}
		static IEnumerable Seen(object o, int k) { var l = new List<object>(); if (k == 8) { int n = N.Count((Array)o); for (int i = 0; i < n; i++) l.Add(N.GetAt(o, i)); } else foreach (object x in (IEnumerable)o) l.Add(x); return l; }
		class From
		{
			readonly string s; int at; internal From(string t) { s = t; } char Now => at < s.Length ? s[at] : '\0'; void Skip() { while (Now is ' ' or '\n' or '\r' or '\t') at++; } bool Is(char c) { Skip(); if (Now != c) return false; at++; return true; } void Must(char c) { if (!Is(c)) throw new FormatException("a text that is no JSON, at " + at); }
			string Text() { Must('"'); var b = new System.Text.StringBuilder(); while (at < s.Length && Now != '"') { char c = s[at++]; if (c == '\\') { c = s[at++]; if (c == 'n') c = '\n'; else if (c == 't') c = '\t'; else if (c == 'r') c = '\r'; } b.Append(c); } at++; return b.ToString(); }
			/// `type` below 0: it is passed over.
			internal object Value(int type)
			{
				Skip(); int k = type < 0 ? -1 : N.ShapeKind(type); char c = Now;
				if (c == '"') { string t = Text(); return k == 1 ? t : k == 10 ? Named(N.TypeName(type), t) : null; }
				if (c == '[') { at++; int of = k is 6 or 8 ? N.ShapeOf(type, 0) : -1; var l = new List<object>(); if (!Is(']')) { do l.Add(Value(of)); while (Is(',')); Must(']'); } if (k is not (6 or 8)) return null; object o = N.New(type, l.Count); for (int i = 0; i < l.Count; i++) if (k == 8) N.SetAt(o, i, l[i]); else ((IList)o).Add(l[i]); return o; }
				if (c == '{')
				{
					at++; object o = k is 0 or 7 ? N.New(type, 0) : null; if (Is('}')) return o;
					do { Skip(); string name = Text(); Must(':'); int field = -1, of = -1; if (k == 7) of = N.ShapeOf(type, 1); else if (k == 0) for (int i = 0; i < N.FieldCount(type); i++) { string f = N.FieldName(type, i); if (f == name || f == ">" + name) { field = i; of = N.FieldType(type, i); } } object v = Value(of); if (k == 7) ((IDictionary)o).Add(name, v); else if (field >= 0 && v != null) N.SetField(o, field, v); } while (Is(',')); Must('}'); return o;
				}
				int from = at; while (at < s.Length && Now is not (',' or ']' or '}' or ' ' or '\n' or '\r' or '\t')) at++; string w = s.Substring(from, at - from); if (w == "") throw new FormatException("a text that is no JSON, at " + at); if (w == "null") return null; if (w is "true" or "false") return k == 5 ? (object)(w == "true") : null;
				if (!N.Parse(w, out double d)) throw new FormatException("a number was expected: " + w); return k switch { 2 => (object)(int)d, 3 => (object)(float)d, 4 => (object)d, 9 => (object)(long)d, _ => null };
			}
			static object Named(string type, string s) => type.EndsWith(".NPCDefinition") ? NPCDefinition.FromString(s) : type.EndsWith(".ItemDefinition") ? ItemDefinition.FromString(s) : type.EndsWith(".TileDefinition") ? TileDefinition.FromString(s) : null;
		}
	}
}

// ---- The game

namespace Microsoft.Xna.Framework.Input
{
	public enum ButtonState { Released, Pressed } public struct MouseState { internal int Held, Turned; public int X => Main.mouseX; public int Y => Main.mouseY; public int ScrollWheelValue => Turned; static ButtonState Is(bool v) => v ? ButtonState.Pressed : ButtonState.Released; public ButtonState LeftButton => Is((Held & 1) != 0); public ButtonState RightButton => Is((Held & 2) != 0); public ButtonState MiddleButton => Is((Held & 4) != 0); }
	/// As the buttons are, whatever a mod has said of them in `Main`.
	public static class Mouse { internal static int Turned; public static MouseState GetState() => new() { Turned = Turned, Held = (Main.Of("POINTER_LEFT") != 0 ? 1 : 0) | (Main.Of("POINTER_RIGHT") != 0 ? 2 : 0) | (Main.Of("POINTER_MIDDLE") != 0 ? 4 : 0) }; }
}
namespace Terraria
{
	public class Projectile : Entity { internal Projectile(int slot) { whoAmI = slot; What = G.PROJECTILE; } public int owner => (int)Number("OWNER"); public int aiStyle => (int)Number("AI_STYLE"); public int type => (int)Number("KIND"); public bool friendly => Number("FRIENDLY") != 0; public bool hostile => Number("HOSTILE") != 0; public int damage => (int)Number("DAMAGE"); public void Kill() { if (active) G.End(whoAmI); } }
	public class Dust
	{
		readonly int slot; internal Dust(int n) { slot = n; } static readonly Dictionary<string, int> fields = new(); static int Nr(string n) { if (!fields.TryGetValue(n, out int f)) fields[n] = f = G.Field(G.DUST, n); return f; } float F(string n) => G.Get(G.DUST, slot, Nr(n)); void F(string n, double v) => G.Set(G.DUST, slot, Nr(n), v);
		public Vector2 position { get => new(F("X"), F("Y")); set { F("X", value.X); F("Y", value.Y); } } public Vector2 velocity { get => new(F("SPEED_X"), F("SPEED_Y")); set { F("SPEED_X", value.X); F("SPEED_Y", value.Y); } } public float scale { get => F("SCALE"); set => F("SCALE", value); } public bool noGravity { get => F("NO_GRAVITY") != 0; set => F("NO_GRAVITY", value ? 1 : 0); }
		public static Dust NewDustPerfect(Vector2 at, int type, Vector2? speed = null, int alpha = 0, Color c = default, float scale = 1) { var d = new Dust(NewDust(at, 0, 0, type, 0, 0, alpha, c, scale)); d.position = at; if (speed is { } s) d.velocity = s; return d; }
		public static int NewDust(Vector2 at, int w, int h, int type, float sx = 0, float sy = 0, int alpha = 0, Color c = default, float scale = 1) { int n = G.Puff(at.X, at.Y, w, h, type, sx, sy, alpha, scale); if (c.PackedValue != 0) new Dust(n).F("COLOR", c.PackedValue); return n; }
	}
	public static class Framing { public static Tile GetTileSafely(int x, int y) => Main.tile[x, y]; }
	public static class Collision
	{
		static int Bits(float v) => N.ToBits(v); static string Box(Vector2 at, float w, float h) => Bits(at.X) + ":" + Bits(at.Y) + ":" + Bits(w) + ":" + Bits(h); static float Half(long v, int up) => (float)N.FromBits((int)(v >> up));
		public static bool CheckAABBvAABBCollision(Vector2 a, Vector2 s, Vector2 b, Vector2 z) => G.Meet(a, s, b, z); public static bool SolidCollision(Vector2 at, int w, int h) => G.Act("SOLID_BOX", 0, at.X, at.Y, w, h, 0, 0, 0) != 0; public static bool LavaCollision(Vector2 at, int w, int h) => G.Act("LAVA_BOX", 0, at.X, at.Y, w, h, 0, 0, 0) != 0; public static bool WetCollision(Vector2 at, int w, int h) => G.Act("WET_BOX", 0, at.X, at.Y, w, h, 0, 0, 0) != 0;
		/// Which way is down is the usual one.
		public static Vector2 TileCollision(Vector2 at, Vector2 speed, int w, int h, bool fallThrough = false, bool fall2 = false, int gravDir = 1) { long v = G.Act("TILE_STOP", 0, at.X, at.Y, speed.X, speed.Y, w, h, fallThrough ? 1 : 0); return new(Half(v, 32), Half(v, 0)); }
		public static bool AnyHurtingTiles(Vector2 at, int w, int h) => G.Facts("hurts:" + Box(at, w, h), 0)[0] != 0; public static Vector4 SlopeCollision(Vector2 at, Vector2 speed, int w, int h, float gravity = 0, bool fall = false) { var f = G.Facts("slope:" + Bits(at.X) + ":" + Bits(at.Y) + ":" + Bits(speed.X) + ":" + Bits(speed.Y) + ":" + Bits(w) + ":" + Bits(h) + ":" + Bits(gravity), 0); return new(Host.Float(f[0]), Host.Float(f[1]), Host.Float(f[2]), Host.Float(f[3])); }
		internal static void Flash(Rectangle r, int style) => G.Facts("flash:" + Bits(style) + ":" + Bits(r.X) + ":" + Bits(r.Y) + ":" + Bits(r.Width) + ":" + Bits(r.Height), 0);
	}
}
namespace Terraria.DataStructures { public class PlayerDeathReason { } public class EntitySource_DebugCommand : IEntitySource { public string Context { get; } public EntitySource_DebugCommand(string s) { Context = s; } } class Natural : IEntitySource { } }
namespace Terraria.Graphics { public class SpriteViewMatrix { public Matrix ZoomMatrix => Matrix.Identity; public Matrix TransformationMatrix => Matrix.Identity; public Vector2 Zoom => Vector2.One; } }
namespace Terraria.ModLoader
{
	public static class BuildInfo { public static readonly Version tMLVersion = new(2026, 7); public static bool IsStable => true; }
	[Made] public abstract class GlobalTile : ModType { [Never] public virtual void ModifyLight(int i, int j, int type, ref float r, ref float g, ref float b) { } }
	/// `ModifyLight` is asked for a place without a wall, and what it gives there counts for all (`Host.Lights`).
	[Made] public abstract class GlobalWall : ModType { public virtual void ModifyLight(int i, int j, int type, ref float r, ref float g, ref float b) { } }
}
