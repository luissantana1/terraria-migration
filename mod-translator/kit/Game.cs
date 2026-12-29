// Our own writing: what of XNA, ReLogic, Terraria and tModLoader a mod's program that runs as a whole asks for, on the functions of the port (`G`, which
// `rt/src/whole_game.rs` has). Names and what is given are those of tModLoader, so that the mod's program finds them; the rest is ours.
using System; using System.Collections; using System.Collections.Generic; using Microsoft.Xna.Framework; using Microsoft.Xna.Framework.Graphics; using ReLogic.Content; using Terraria; using Terraria.ModLoader; using Terraria.ModLoader.IO;

static class G
{
	// Numbers of the game: what (projectile, npc, player, world, dust, item), which, and the number of the field by its name.
	public static extern int Field(int what, string name); public static extern float Get(int what, int slot, int field); public static extern void Set(int what, int slot, int field, double v); public static extern int Below(int n);
	public static extern int Number(int of, string name); public static extern string Name(int of, int kind); public static extern int Stars(int npc); public static extern int Rarity(int item); public static extern int Value(int item); public static extern int Most(int item); public static extern bool IsSo(string list, int kind);
	public static extern string Text(string key); public static extern byte[] File(string path); public static extern string Picture(string path); public static extern int PictureWidth(string name); public static extern int PictureHeight(string name); public static extern string Mod(int what);
	public static extern void Drop(float x, float y, int item, int stack); public static extern void Sound(string name); public static extern void Say(string text, int r, int g, int b); public static extern void Light(float x, float y, float r, float g, float b); public static extern bool Pressed(string key); public static extern bool Held(string key);
	public static extern string Kept(int player, string name); public static extern void Keep(int player, string name, string text); public static extern object MakeAgain(int type); public static extern void Warn(string text);
	// Drawing, in the interface's points; colors as XNA has them (multiplied with their alpha), 0xAABBGGRR.
	public static extern void Shape(float x, float y, float w, float h, float r1, float r2, float r3, float r4, uint color, float border, uint rim); public static extern void Letters(int font, float x, float y, float sx, float sy, string text, uint color, float border, uint rim); public static extern float TextWidth(int font, string text); public static extern float TextHeight(int font, string text);
	public static extern void Icon(float x, float y, float limit, float scale, uint color, int item); public static extern void Sprite(string name, float x, float y, float sx, float sy, uint color, float turn, float ox, float oy); public static extern void Clip(float x, float y, float w, float h); public static extern void ClipEnds(); public static extern void Claim(float x, float y, float w, float h); public static extern void Hint(string text); public static extern void HintItem(int item, int stack); public static extern void InWorld(float x, float y, float scale, uint color, string text);
	public static extern string Typed(); public static extern void Cross(float x, float y, float size, float round, uint color, float border, uint rim);
	public const int NPC = 1, PLAYER = 2, WORLD = 3, ITEM = 5;
}

// ---- XNA

namespace Microsoft.Xna.Framework
{
	public struct Vector2
	{
		public float X, Y; public Vector2(float x, float y) { X = x; Y = y; } public Vector2(float v) { X = Y = v; } public static Vector2 Zero => default; public static Vector2 One => new(1, 1); public static Vector2 UnitX => new(1, 0); public static Vector2 UnitY => new(0, 1);
		public static Vector2 operator +(Vector2 a, Vector2 b) => new(a.X + b.X, a.Y + b.Y); public static Vector2 operator -(Vector2 a, Vector2 b) => new(a.X - b.X, a.Y - b.Y); public static Vector2 operator -(Vector2 a) => new(-a.X, -a.Y); public static Vector2 operator *(Vector2 a, Vector2 b) => new(a.X * b.X, a.Y * b.Y); public static Vector2 operator *(Vector2 a, float b) => new(a.X * b, a.Y * b); public static Vector2 operator *(float b, Vector2 a) => new(a.X * b, a.Y * b); public static Vector2 operator /(Vector2 a, Vector2 b) => new(a.X / b.X, a.Y / b.Y); public static Vector2 operator /(Vector2 a, float b) { float f = 1f / b; return new(a.X * f, a.Y * f); }
		public static bool operator ==(Vector2 a, Vector2 b) => a.X == b.X && a.Y == b.Y; public static bool operator !=(Vector2 a, Vector2 b) => !(a == b); public override bool Equals(object o) => o is Vector2 v && v == this; public override int GetHashCode() => X.GetHashCode() + Y.GetHashCode();
		public float Length() => (float)Math.Sqrt(X * X + Y * Y); public float LengthSquared() => X * X + Y * Y; public static float Distance(Vector2 a, Vector2 b) => (a - b).Length(); public static float Dot(Vector2 a, Vector2 b) => a.X * b.X + a.Y * b.Y; public static Vector2 Normalize(Vector2 v) => v * (1f / v.Length()); public void Normalize() { float f = 1f / Length(); X *= f; Y *= f; } public static Vector2 Lerp(Vector2 a, Vector2 b, float t) => new(MathHelper.Lerp(a.X, b.X, t), MathHelper.Lerp(a.Y, b.Y, t));
	}
	public struct Vector3 { public float X, Y, Z; public Vector3(float x, float y, float z) { X = x; Y = y; Z = z; } public static Vector3 Zero => default; public static Vector3 One => new(1, 1, 1); public static Vector3 operator *(Vector3 a, float b) => new(a.X * b, a.Y * b, a.Z * b); public static Vector3 operator +(Vector3 a, Vector3 b) => new(a.X + b.X, a.Y + b.Y, a.Z + b.Z); public static Vector3 operator -(Vector3 a, Vector3 b) => new(a.X - b.X, a.Y - b.Y, a.Z - b.Z); }
	public struct Vector4
	{
		public float X, Y, Z, W; public Vector4(float x, float y, float z, float w) { X = x; Y = y; Z = z; W = w; } public Vector4(float v) { X = Y = Z = W = v; } public static Vector4 Zero => default; public static Vector4 One => new(1f);
		public static Vector4 operator *(Vector4 a, float b) => new(a.X * b, a.Y * b, a.Z * b, a.W * b); public static Vector4 operator +(Vector4 a, Vector4 b) => new(a.X + b.X, a.Y + b.Y, a.Z + b.Z, a.W + b.W); public static Vector4 operator -(Vector4 a, Vector4 b) => new(a.X - b.X, a.Y - b.Y, a.Z - b.Z, a.W - b.W); public static bool operator ==(Vector4 a, Vector4 b) => a.X == b.X && a.Y == b.Y && a.Z == b.Z && a.W == b.W; public static bool operator !=(Vector4 a, Vector4 b) => !(a == b); public override bool Equals(object o) => o is Vector4 v && v == this; public override int GetHashCode() => X.GetHashCode();
	}
	public struct Point { public int X, Y; public Point(int x, int y) { X = x; Y = y; } }
	public struct Rectangle { public int X, Y, Width, Height; public Rectangle(int x, int y, int w, int h) { X = x; Y = y; Width = w; Height = h; } public int Left => X; public int Top => Y; public int Right => X + Width; public int Bottom => Y + Height; public bool Contains(Point p) => p.X >= X && p.Y >= Y && p.X < Right && p.Y < Bottom; }
	public struct Color
	{
		uint all; static int In(int v) => v < 0 ? 0 : v > 255 ? 255 : v; static int In(float v) => v < 0 ? 0 : v > 255 ? 255 : (int)v; public uint PackedValue { get => all; set => all = value; }
		public Color(int r, int g, int b) { all = (uint)(In(r) | In(g) << 8 | In(b) << 16) | 0xff000000u; } public Color(int r, int g, int b, int a) { all = (uint)(In(r) | In(g) << 8 | In(b) << 16) | (uint)In(a) << 24; } public Color(float r, float g, float b) { all = (uint)(In(r * 255) | In(g * 255) << 8 | In(b * 255) << 16) | 0xff000000u; } public Color(float r, float g, float b, float a) { all = (uint)(In(r * 255) | In(g * 255) << 8 | In(b * 255) << 16) | (uint)In(a * 255) << 24; } public Color(Vector3 v) : this(v.X, v.Y, v.Z) { }
		public byte R { get => (byte)all; set => all = all & 0xffffff00u | value; } public byte G { get => (byte)(all >> 8); set => all = all & 0xffff00ffu | (uint)value << 8; } public byte B { get => (byte)(all >> 16); set => all = all & 0xff00ffffu | (uint)value << 16; } public byte A { get => (byte)(all >> 24); set => all = all & 0xffffffu | (uint)value << 24; }
		public static Color operator *(Color c, float s) => new(In(c.R * s), In(c.G * s), In(c.B * s), In(c.A * s)); public static bool operator ==(Color a, Color b) => a.all == b.all; public static bool operator !=(Color a, Color b) => a.all != b.all; public override bool Equals(object o) => o is Color c && c.all == all; public override int GetHashCode() => (int)all;
		public static Color Lerp(Color a, Color b, float t) { t = MathHelper.Clamp(t, 0, 1); return new(In(MathHelper.Lerp(a.R, b.R, t)), In(MathHelper.Lerp(a.G, b.G, t)), In(MathHelper.Lerp(a.B, b.B, t)), In(MathHelper.Lerp(a.A, b.A, t))); } public Vector3 ToVector3() => new(R / 255f, G / 255f, B / 255f); public Vector4 ToVector4() => new(R / 255f, G / 255f, B / 255f, A / 255f);
		public static Color Transparent => default; public static Color Black => new(0, 0, 0); public static Color White => new(255, 255, 255); public static Color Yellow => new(255, 255, 0); public static Color Red => new(255, 0, 0); public static Color Green => new(0, 128, 0); public static Color Blue => new(0, 0, 255); public static Color Gray => new(128, 128, 128); public static Color Orange => new(255, 165, 0); public static Color Gold => new(255, 215, 0); public static Color LightGray => new(211, 211, 211); public static Color DarkGray => new(169, 169, 169); public static Color Cyan => new(0, 255, 255); public static Color Purple => new(128, 0, 128); public static Color Pink => new(255, 192, 203);
	}
	public static class MathHelper { public const float Pi = 3.1415927f, TwoPi = 6.2831855f, PiOver2 = 1.5707964f; public static float Clamp(float v, float a, float b) { v = v > b ? b : v; return v < a ? a : v; } public static int Clamp(int v, int a, int b) => v < a ? a : v > b ? b : v; public static float Lerp(float a, float b, float t) => a + (b - a) * t; public static float Max(float a, float b) => a > b ? a : b; public static float Min(float a, float b) => a < b ? a : b; }
	/// Only what moves and stretches on the window.
	public struct Matrix { public float M11, M22, M41, M42; public static Matrix Identity => new() { M11 = 1, M22 = 1 }; public static Matrix CreateScale(float x, float y, float z) => new() { M11 = x, M22 = y }; public static Matrix CreateScale(float s) => new() { M11 = s, M22 = s }; public static Matrix CreateTranslation(float x, float y, float z) => new() { M11 = 1, M22 = 1, M41 = x, M42 = y }; public static Matrix operator *(Matrix a, Matrix b) => new() { M11 = a.M11 * b.M11, M22 = a.M22 * b.M22, M41 = a.M41 * b.M11 + b.M41, M42 = a.M42 * b.M22 + b.M42 }; }
	public class GameTime { public TimeSpan TotalGameTime { get; set; } public TimeSpan ElapsedGameTime { get; set; } }
}
namespace Microsoft.Xna.Framework.Graphics
{
	public class GraphicsDevice { public SamplerStateCollection SamplerStates { get; } = new(); } public class SamplerStateCollection { public SamplerState this[int i] { get => null; set { } } } public class SamplerState { public static readonly SamplerState PointClamp = new(), LinearClamp = new(); } public class BlendState { public static readonly BlendState AlphaBlend = new(), Additive = new(); } public class DepthStencilState { public static readonly DepthStencilState None = new(); } public class RasterizerState { public static readonly RasterizerState CullNone = new(), CullCounterClockwise = new(); } public class Effect { }
	public enum SpriteSortMode { Deferred, Immediate, Texture, BackToFront, FrontToBack } public abstract class GraphicsResource { public GraphicsDevice GraphicsDevice => Main.Device; }
	public class Texture2D : GraphicsResource { public string Name; public int Width { get; } public int Height { get; } public Texture2D(string name) { Name = name; Width = G.PictureWidth(name); Height = G.PictureHeight(name); } } public class RenderTarget2D : Texture2D { public RenderTarget2D() : base("") { } }
	public class SpriteBatch : GraphicsResource { public void Begin(SpriteSortMode a, BlendState b, SamplerState c, DepthStencilState d, RasterizerState e, Effect f, Matrix m) { } public void Begin() { } public void End() { } }
}
namespace ReLogic.Content
{
	public enum AssetRequestMode { DoNotLoad, ImmediateLoad, AsyncLoad }
	public class Asset<T> where T : class { T made; readonly string path; public string Name => path; public bool IsLoaded => true; public Asset(string p, T v) { path = p; made = v; } public T Value => made; }
	/// The mod's pictures. Each is made once: the same path gives the same one.
	public class AssetRepository { readonly Dictionary<string, object> all = new(); public Asset<T> Request<T>(string path, AssetRequestMode mode = AssetRequestMode.AsyncLoad) where T : class { if (all.TryGetValue(path, out object o)) return (Asset<T>)o; string name = G.Picture(path) ?? throw new KeyNotFoundException("the mod has no picture " + path); var a = new Asset<T>(path, (T)(object)new Texture2D(name)); all[path] = a; return a; } }
}
namespace ReLogic.Graphics { public class DynamicSpriteFont { public readonly int Kind; public DynamicSpriteFont(int k) { Kind = k; } public Vector2 MeasureString(string s) => new(G.TextWidth(Kind, s), G.TextHeight(Kind, s)); public int LineSpacing => (int)G.TextHeight(Kind, "A"); } }
namespace ReLogic.Reflection { public class IdDictionary { readonly int of; public IdDictionary(int o) { of = o; } public bool TryGetId(string name, out int id) { id = Host.NumberOf(of, name); return id > 0; } public string GetName(int id) => G.Name(of, id); } }
namespace log4net { public interface ILog { void WarnFormat(string f, params object[] a); void Warn(object o); void Info(object o); void Error(object o); void Debug(object o); } class Log : ILog { public void WarnFormat(string f, params object[] a) => G.Warn(a.Length == 0 ? f : string.Format(f, a)); public void Warn(object o) => G.Warn(o?.ToString()); public void Info(object o) { } public void Error(object o) => G.Warn(o?.ToString()); public void Debug(object o) { } } }
namespace Core { [Is("System.Version")] class Vers { readonly string s; public Vers(string t) { s = t; } public override string ToString() => s; } }

// ---- Terraria

namespace Terraria
{
	public class Entity
	{
		public int whoAmI; protected int What = -1; static readonly int[] x = new int[6], y = new int[6], vx = new int[6], vy = new int[6], w = new int[6], h = new int[6], on = new int[6]; Vector2 ownAt, ownSpeed; int ownWidth, ownHeight;
		static void Known(int k) { if (x[k] == 0 && w[k] == 0) { x[k] = G.Field(k, "X"); y[k] = G.Field(k, "Y"); vx[k] = G.Field(k, "SPEED_X"); vy[k] = G.Field(k, "SPEED_Y"); w[k] = G.Field(k, "WIDTH"); h[k] = G.Field(k, "HEIGHT"); on[k] = G.Field(k, "ACTIVE"); } } float Of(int[] f) { Known(What); return G.Get(What, whoAmI, f[What]); } void To(int[] f, float v) { Known(What); G.Set(What, whoAmI, f[What], v); }
		public Vector2 position { get => What < 0 ? ownAt : new(Of(x), Of(y)); set { if (What < 0) ownAt = value; else { To(x, value.X); To(y, value.Y); } } } public Vector2 velocity { get => What < 0 ? ownSpeed : new(Of(vx), Of(vy)); set { if (What < 0) ownSpeed = value; else { To(vx, value.X); To(vy, value.Y); } } } public int width { get => What < 0 ? ownWidth : (int)Of(w); set { if (What < 0) ownWidth = value; else To(w, value); } } public int height { get => What < 0 ? ownHeight : (int)Of(h); set { if (What < 0) ownHeight = value; else To(h, value); } }
		public bool active { get => What >= 0 && Of(on) != 0; set { if (What >= 0) To(on, value ? 1 : 0); } } public Vector2 Center { get => position + new Vector2(width, height) * 0.5f; set => position = value - new Vector2(width, height) * 0.5f; }
	}
	public class Player : Entity
	{
		public Player(int slot) { whoAmI = slot; What = G.PLAYER; } readonly Dictionary<string, int> fields = new(); float F(string n) { if (!fields.TryGetValue(n, out int f)) fields[n] = f = G.Field(G.PLAYER, n); return G.Get(G.PLAYER, whoAmI, f); } bool Z(string n) => F(n) != 0; void P(string n, double v) => G.Set(G.PLAYER, whoAmI, G.Field(G.PLAYER, n), v);
		public float luck => F("LUCK"); public int statLife => (int)F("LIFE"); public int statLifeMax2 => (int)F("LIFE_MAX"); public int statMana => (int)F("MANA"); public bool dead => Z("DEAD"); public bool mouseInterface { get => false; set { } }
		public bool ZoneBeach => Z("ZONE_BEACH"); public bool ZoneCorrupt => Z("ZONE_CORRUPT"); public bool ZoneCrimson => Z("ZONE_CRIMSON"); public bool ZoneDesert => Z("ZONE_DESERT"); public bool ZoneDungeon => Z("ZONE_DUNGEON"); public bool ZoneHallow => Z("ZONE_HALLOW"); public bool ZoneJungle => Z("ZONE_JUNGLE"); public bool ZoneSnow => Z("ZONE_SNOW"); public bool ZoneSkyHeight => Z("ZONE_SKY_HEIGHT"); public bool ZoneUnderworldHeight => Z("ZONE_UNDERWORLD_HEIGHT"); public bool ZoneOverworldHeight => Z("ZONE_OVERWORLD_HEIGHT"); public bool ZoneGlowshroom => Z("ZONE_GLOWSHROOM"); public bool ZoneMeteor => Z("ZONE_METEOR"); public bool ZoneGraveyard => Z("ZONE_GRAVEYARD");
		float Row => (float)Math.Floor(Center.Y / 16f); public bool ZoneRockLayerHeight => !ZoneUnderworldHeight && Row > Main.Of("ROCK"); public bool ZoneDirtLayerHeight => Row <= Main.Of("ROCK") && Row > Main.Of("SURFACE"); public bool ZonePurity => !(ZoneBeach || ZoneCorrupt || ZoneCrimson || ZoneDesert || ZoneDungeon || ZoneHallow || ZoneJungle || ZoneSnow || ZoneGlowshroom || ZoneMeteor || ZoneGraveyard || Z("ZONE_LIHZHARD_TEMPLE") || Z("ZONE_TOWER_NEBULA") || Z("ZONE_TOWER_SOLAR") || Z("ZONE_TOWER_STARDUST") || Z("ZONE_TOWER_VORTEX") || Z("ZONE_SHIMMER")); public bool ZoneForest => ZonePurity && ZoneOverworldHeight;
		public T GetModPlayer<T>() where T : ModPlayer => TryGetModPlayer(out T v) ? v : throw new KeyNotFoundException("a player has no " + typeof(T).Name); public bool TryGetModPlayer<T>(out T v) where T : ModPlayer { foreach (var p in Host.PartsOf(whoAmI)) if (p is T t) { v = t; return true; } v = null; return false; }
		public void QuickSpawnItem(DataStructures.IEntitySource from, int item, int stack = 1) { while (stack > 0) { int n = Math.Min(stack, G.Most(item)); G.Drop(Center.X, Center.Y, item, n); stack -= n; } }
	}
	public class NPC : Entity { readonly int kind = -1, harm; public NPC(int slot) { whoAmI = slot; What = G.NPC; kind = (int)G.Get(What, slot, G.Field(What, "KIND")); harm = (int)G.Get(What, slot, G.Field(What, "DEF_DAMAGE")); } public int type => kind; public int damage => harm; }
	public class Item : Entity
	{
		public const int CommonMaxStack = 9999; int ownType, ownStack, ownMost = -1, ownRare = int.MinValue, ownValue = -1; static int kind, count; public int ResearchUnlockCount { get; set; } public bool favorited; public Color color => default;
		public Item() { } public Item(int t, int s = 1, int prefix = 0) { ownType = t; ownStack = s; } public static Item At(int slot) => new() { whoAmI = slot, What = G.ITEM }; float F(ref int f, string n) { if (f == 0) f = G.Field(G.ITEM, n); return G.Get(G.ITEM, whoAmI, f); }
		public int type { get => What < 0 ? ownType : (int)F(ref kind, "KIND"); set => ownType = value; } public int stack { get => What < 0 ? ownStack : (int)F(ref count, "STACK"); set { if (What < 0) ownStack = value; else { F(ref count, "STACK"); G.Set(G.ITEM, whoAmI, count, value); } } } public bool IsAir => type <= 0 || stack <= 0; public string Name => type <= 0 ? "" : G.Name(0, type); public string HoverName => stack > 1 ? Name + " (" + stack + ")" : Name;
		public int maxStack { get => ownMost >= 0 ? ownMost : type <= 0 ? 1 : G.Most(type); set => ownMost = value; } public int rare { get => ownRare != int.MinValue ? ownRare : type <= 0 ? 0 : G.Rarity(type); set => ownRare = value; } public int value { get => ownValue >= 0 ? ownValue : type <= 0 ? 0 : G.Value(type); set => ownValue = value; } public Item Clone() => new(type, stack) { ownMost = ownMost, ownRare = ownRare, ownValue = ownValue }; public static int sellPrice(int platinum = 0, int gold = 0, int silver = 0, int copper = 0) => 5 * (copper + 100 * (silver + 100 * (gold + 100 * platinum))); public static int buyPrice(int platinum = 0, int gold = 0, int silver = 0, int copper = 0) => copper + 100 * (silver + 100 * (gold + 100 * platinum));
	}
	public class Main
	{
		static readonly Dictionary<string, int> fields = new(); internal static float Of(string n) { if (!fields.TryGetValue(n, out int f)) fields[n] = f = G.Field(G.WORLD, n); return G.Get(G.WORLD, 0, f); }
		public static readonly Main instance = new(); public static readonly Player[] player = new Player[256]; public static Player Of(int slot) => player[slot] ??= new Player(slot); public static int myPlayer => (int)Of("ME"); public static Player LocalPlayer => Of(myPlayer); public static int netMode => (int)Of("SIDE"); public static bool dedServ => netMode == 2; public static float UIScale { get { float z = Of("VIEW_SCALE"); return z > 0 ? z : 1; } } public static float bottomWorld => Of("HEIGHT") * 16; public static bool gameMenu => false; public static bool hardMode => Of("HARD_MODE") != 0; public static bool playerInventory { get => Of("PLAYER_INVENTORY") != 0; set { } } public static bool showItemText => Of("SHOW_ITEM_TEXT") != 0;
		public static int screenWidth => (int)(Of("VIEW_WIDTH") / UIScale); public static int screenHeight => (int)(Of("VIEW_HEIGHT") / UIScale); public static int mouseX => (int)(Of("POINTER_X") / UIScale); public static int mouseY => (int)(Of("POINTER_Y") / UIScale); public static Vector2 MouseScreen => new(mouseX, mouseY); public static Utilities.UnifiedRandom rand { get; } = new(); public static readonly PopupText[] popupText = new PopupText[20]; internal static readonly GraphicsDevice Device = new(); public static readonly SpriteBatch spriteBatch = new();
		static Main() { for (int i = 0; i < popupText.Length; i++) popupText[i] = new PopupText(); } public void LoadItem(int type) { var all = GameContent.TextureAssets.Item; if (all[type] != null) return; string own = Host.PictureOfItem(type), name = own ?? "Images/Item_" + type; all[type] = new Asset<Texture2D>(name, new Texture2D(name)); }
		public static void NewText(object o, Color? c = null) { var k = c ?? Color.White; G.Say(o?.ToString(), k.R, k.G, k.B); } public static void NewText(string s, byte r = 255, byte g = 255, byte b = 255) => G.Say(s, r, g, b); static readonly Dictionary<int, int> frames = new(); public static void RegisterItemAnimation(int item, DataStructures.DrawAnimation a) => frames[item] = a.FrameCount; internal static Vector2 SizeOfItem(int type) { var t = GameContent.TextureAssets.Item[type].Value; return new(t.Width, t.Height / (frames.TryGetValue(type, out int n) && n > 0 ? n : 1)); }
	}
	/// What a mod puts around the game's own tick: it runs at the start of each.
	public static class On_Main { public delegate void orig_Update(Main self, GameTime time); public delegate void hook_Update(orig_Update orig, Main self, GameTime time); internal static hook_Update All; public static event hook_Update Update { add => All += value; remove => All -= value; } }
	public struct AdvancedPopupRequest { public string Text; public Color Color; public int DurationInFrames; public Vector2 Velocity; } public enum PopupTextContext { RegularItemPickup, ItemPickupToVoidContainer, SonarAlert, ItemReforge, ItemCraft, ItemReforge_Best, Advanced }
	public class PopupText
	{
		public Vector2 position, velocity; public float alpha = 1, scale = 1, rotation; public int alphaDir = 1, lifeTime; public string name; public long stack; public Color color; public bool active, freeAdvanced, NoStack, coinText, expert, master, sonar; public PopupTextContext context;
		public static void ResetText(PopupText t) { t.NoStack = t.coinText = t.expert = t.master = t.sonar = t.freeAdvanced = false; t.scale = 0; t.rotation = 0; t.alpha = 1; t.alphaDir = -1; } Vector2 Box() { var s = GameContent.FontAssets.MouseText.Value.MeasureString(name) * scale; s.Y *= 0.8f; return s; }
		static bool Meet(PopupText a, Vector2 s, PopupText b, Vector2 z) => Math.Abs(a.position.X - b.position.X) * 2 < s.X + z.X && Math.Abs(a.position.Y - b.position.Y) * 2 < s.Y + z.Y;
		/// One tick: as vanilla's goes up, makes room for another, and ends.
		internal void Go(int me)
		{
			alpha += alphaDir * 0.01f; if (alpha <= 0.7f) { alpha = 0.7f; alphaDir = 1; } if (alpha >= 1f) { alpha = 1f; alphaDir = -1; } bool meets = false; var s = Box(); int count = 0; foreach (var o in Main.popupText) if (o.active) count++;
			for (int i = 0; i < Main.popupText.Length; i++) { var o = Main.popupText[i]; if (o.active && i != me && Meet(this, s, o, o.Box()) && (position.Y < o.position.Y || position.Y == o.position.Y && me < i)) { meets = true; o.lifeTime = lifeTime = 60 + 15 * Math.Min(3, count); } }
			if (!meets) { velocity.Y *= 0.86f; if (scale == 1) velocity.Y *= 0.4f; } else if (velocity.Y > -6) velocity.Y -= 0.2f; else velocity.Y *= 0.86f; velocity.X *= 0.93f; position += velocity;
			if (--lifeTime <= 0) { scale -= 0.03f; if (scale < 0.1f) active = false; lifeTime = 0; } else if (scale < 1) scale = Math.Min(1, scale + 0.1f);
		}
		internal void Draw() { var s = GameContent.FontAssets.MouseText.Value.MeasureString(name); if (scale > 0) G.InWorld(position.X + s.X / 2 - s.X * scale / 2, position.Y + s.Y / 2 - s.Y * scale / 2, scale, (color * (scale * alpha)).PackedValue, name); }
	}
	public class Condition
	{
		readonly string mark; readonly Func<bool> asks; public Condition(string text, Func<bool> f) { asks = f; } Condition(string m) { mark = m; } public bool IsMet() => mark != null ? Main.Of(mark) != 0 : asks();
		public static readonly Condition Hardmode = new("HARD_MODE"), DownedKingSlime = new("DOWNED_SLIME_KING"), DownedEyeOfCthulhu = new("DOWNED_BOSS1"), DownedEowOrBoc = new("DOWNED_BOSS2"), DownedSkeletron = new("DOWNED_BOSS3"), DownedQueenBee = new("DOWNED_QUEEN_BEE"), DownedMechBossAny = new("DOWNED_MECH_BOSS_ANY"), DownedPlantera = new("DOWNED_PLANT_BOSS"), DownedGolem = new("DOWNED_GOLEM_BOSS"), DownedCultist = new("DOWNED_ANCIENT_CULTIST"), DownedMoonLord = new("DOWNED_MOONLORD");
	}
	public static class Lighting { public static void AddLight(Vector2 at, Vector3 c) => G.Light(at.X, at.Y, c.X, c.Y, c.Z); public static void AddLight(Vector2 at, float r, float g, float b) => G.Light(at.X, at.Y, r, g, b); }
	public static class Utils { public static float NextFloat(this Utilities.UnifiedRandom r, float a, float b) => a + (b - a) * r.NextFloat(); /* The port opens nothing on the computer: the address is said. */ public static void OpenToURL(string url) => Main.NewText(url, 120, 200, 255); }
}
namespace Terraria.Utilities { public class UnifiedRandom { public int Next(int n) => G.Below(n); public int Next(int a, int b) => a + G.Below(b - a); public double NextDouble() => G.Below(int.MaxValue) * (1.0 / int.MaxValue); public float NextFloat() => (float)NextDouble(); } }
namespace Terraria.DataStructures { public interface IEntitySource { } public class DrawAnimation { public int Frame, FrameCounter, TicksPerFrame, FrameCount; } public class DrawAnimationVertical : DrawAnimation { public DrawAnimationVertical(int ticks, int count, bool back = false) { TicksPerFrame = ticks; FrameCount = count; } } }
namespace Terraria.Localization { public class LocalizedText { public readonly string Key; public LocalizedText(string k) { Key = k; } public string Value => G.Text(Key) ?? Key; public override string ToString() => Value; public string Format(params object[] a) => string.Format(Value, a); } public static class Language { static readonly Dictionary<string, LocalizedText> all = new(); public static LocalizedText GetText(string key) { if (!all.TryGetValue(key, out var t)) all[key] = t = new(key); return t; } public static string GetTextValue(string key) => GetText(key).Value; public static string GetTextValue(string key, object a) => string.Format(GetText(key).Value, a); public static string GetTextValue(string key, object a, object b) => string.Format(GetText(key).Value, a, b); public static string GetTextValue(string key, object a, object b, object c) => string.Format(GetText(key).Value, a, b, c); public static string GetTextValue(string key, params object[] all) => string.Format(GetText(key).Value, all); } }
namespace Terraria.Audio { public struct SoundStyle { public string Name; public float Volume; } public delegate bool SoundUpdateCallback(object sound); public struct SlotId { } public static class SoundEngine { public static SlotId PlaySound(in SoundStyle s, Vector2? at = null, SoundUpdateCallback f = null) { G.Sound(s.Name); return default; } } }
namespace Terraria.ID
{
	public static class SoundID { static Audio.SoundStyle Of(string n) => new() { Name = n, Volume = 1 }; public static readonly Audio.SoundStyle Grab = Of("Grab"), MenuTick = Of("MenuTick"), MenuOpen = Of("MenuOpen"), MenuClose = Of("MenuClose"), Coins = Of("Coins"); }
	public static class ItemID { public static readonly ReLogic.Reflection.IdDictionary Search = new(0); /* What is said here the translator has read already. */ public static class Sets { public static readonly bool[] AnimatesAsSoul = new bool[Host.Kinds], ItemNoGravity = new bool[Host.Kinds], IsAPickup = new bool[Host.Kinds], IgnoresEncumberingStone = new bool[Host.Kinds], ItemIconPulse = new bool[Host.Kinds]; } }
	public static class NPCID { public static class Sets { public static readonly bool[] ProjectileNPC = All(); static bool[] All() { var a = new bool[Host.Kinds]; for (int i = 1; i < 700; i++) a[i] = G.IsSo("NPCID.Sets.ProjectileNPC", i); return a; } } }
	public static class ContentSamples { public static readonly Dictionary<int, int> NpcBestiaryRarityStars = Stars(); static Dictionary<int, int> Stars() { var d = new Dictionary<int, int>(); for (int i = -65; i < 700; i++) { int s = G.Stars(i); if (s > 0) d[i] = s; } return d; } }
}
namespace Terraria.GameContent
{
	public static class TextureAssets { public static readonly Asset<Texture2D>[] Item = new Asset<Texture2D>[Host.Kinds]; } public static class FontAssets { static Asset<ReLogic.Graphics.DynamicSpriteFont> Of(int k) => new("font " + k, new(k)); public static readonly Asset<ReLogic.Graphics.DynamicSpriteFont> ItemStack = Of(0), MouseText = Of(1), DeathText = Of(2); }
	namespace UI { public class ItemRarity { public static readonly Dictionary<int, Color> _rarities = new() { [-11] = new(255, 175, 0), [-1] = new(130, 130, 130), [1] = new(150, 150, 255), [2] = new(150, 255, 150), [3] = new(255, 200, 150), [4] = new(255, 150, 150), [5] = new(255, 150, 255), [6] = new(210, 160, 255), [7] = new(150, 255, 10), [8] = new(255, 255, 10), [9] = new(5, 200, 255), [10] = new(255, 40, 100), [11] = new(180, 40, 255) }; public static Color GetColor(int r) => _rarities.TryGetValue(r, out var c) ? c : Color.White; } }
	namespace ItemDropRules
	{
		public struct DropAttemptInfo { public NPC npc; public Player player; } public interface IProvideItemConditionDescription { string GetConditionDescription(); } public interface IItemDropRuleCondition : IProvideItemConditionDescription { bool CanDrop(DropAttemptInfo info); bool CanShowItemDropInUI(); } public interface IItemDropRule { }
		class Rule : IItemDropRule { public IItemDropRuleCondition If; public int Item, One, Of, Least, Most; } public static class ItemDropRule { public static IItemDropRule ByCondition(IItemDropRuleCondition c, int item, int chanceDenominator = 1, int minimumDropped = 1, int maximumDropped = 1, int chanceNumerator = 1) => new Rule { If = c, Item = item, One = chanceNumerator, Of = chanceDenominator, Least = minimumDropped, Most = maximumDropped }; public static IItemDropRule Common(int item, int chanceDenominator = 1, int minimumDropped = 1, int maximumDropped = 1) => ByCondition(null, item, chanceDenominator, minimumDropped, maximumDropped); }
	}
}
namespace Terraria.GameInput { public class TriggersSet { } }

// ---- tModLoader

namespace Terraria.ModLoader
{
	public abstract class ModType { public Mod Mod => Host.Own; public string Name => GetType().Name; public string FullName => Mod.Name + "/" + Name; public virtual void Load() { } public virtual void Unload() { } public virtual void SetStaticDefaults() { } }
	[Made] public class Mod { public string Name => G.Mod(0); public Version Version { get; } = new(G.Mod(1)); public string DisplayName { get; set; } = G.Mod(2); public log4net.ILog Logger { get; } = new log4net.Log(); public AssetRepository Assets { get; } = new(); public virtual void Load() { } public virtual void Unload() { } public virtual void PostSetupContent() { } public virtual object Call(params object[] a) => null; }
	[Made] public abstract class ModSystem : ModType { public virtual void OnModLoad() { } public virtual void PostSetupContent() { } public virtual void OnLocalizationsLoaded() { } public virtual void PostUpdateEverything() { } public virtual void OnWorldLoad() { } }
	[Made] public abstract class ModPlayer : ModType { internal int Slot; public Player Player => Main.Of(Slot); public virtual void PreUpdate() { } public virtual void PostUpdate() { } public virtual void ProcessTriggers(GameInput.TriggersSet s) { } public virtual void OnEnterWorld() { } public virtual void SaveData(TagCompound t) { } public virtual void LoadData(TagCompound t) { } public virtual void Initialize() { } }
	[Made] public abstract class ModItem : ModType { internal string Called; internal int Number; public Item Item { get; internal set; } public int Type => Number; public virtual void SetDefaults() { } public virtual void Update(ref float gravity, ref float maxFallSpeed) { } public virtual bool OnPickup(Player player) => true; public virtual void GrabRange(Player player, ref int grabRange) { } public virtual bool GrabStyle(Player player) => false; }
	[Made] public abstract class GlobalNPC : ModType { public virtual void ModifyNPCLoot(NPC npc, NPCLoot npcLoot) { } } public struct NPCLoot { internal List<GameContent.ItemDropRules.IItemDropRule> All; public GameContent.ItemDropRules.IItemDropRule Add(GameContent.ItemDropRules.IItemDropRule r) { All.Add(r); return r; } }
	public class ModKeybind { readonly string name; internal ModKeybind(string n) { name = n; } public bool JustPressed => G.Pressed(name); public bool Current => G.Held(name); } public static class KeybindLoader { public static ModKeybind RegisterKeybind(Mod mod, string name, string key) => new(name); }
	public static class ModLoader { public static Mod GetMod(string name) => name == Host.Own.Name ? Host.Own : throw new KeyNotFoundException("the mod " + name); public static bool TryGetMod(string name, out Mod m) { m = name == Host.Own.Name ? Host.Own : null; return m != null; } public static bool HasMod(string name) => name == Host.Own.Name; }
	public static class ModContent { public static T GetInstance<T>() where T : class { foreach (object o in Host.All) if (o is T t) return t; return null; } public static int ItemType<T>() where T : ModItem => GetInstance<T>().Number; public static byte[] GetFileBytes(string path) => G.File(path) ?? throw new KeyNotFoundException("the mod has no file " + path); }
	namespace UI { public static class UICommon { public static void TooltipMouseText(string s) => Host.Hint = s; } }
	namespace Config { public enum ConfigScope { ServerSide, ClientSide } [Made] public abstract class ModConfig { public abstract ConfigScope Mode { get; } public virtual void OnChanged() { } public virtual void OnLoaded() { } } }
	namespace IO
	{
		/// What is kept with a character, as a text: a line for each, `kind name value`; what lies in it stands deeper.
		public class TagCompound : IEnumerable<KeyValuePair<string, object>>
		{
			readonly Dictionary<string, object> all = new(); public object this[string k] { get => all.TryGetValue(k, out object o) ? o : null; set => all[k] = value; } public int Count => all.Count; public bool ContainsKey(string k) => all.ContainsKey(k); public void Add(string k, object v) => all[k] = v; public IEnumerator<KeyValuePair<string, object>> GetEnumerator() { foreach (var x in all) yield return x; } IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
			public bool TryGet<T>(string k, out T v) { if (all.TryGetValue(k, out object o) && o is T t) { v = t; return true; } v = default; return false; } public T Get<T>(string k) => TryGet(k, out T v) ? v : default; public double GetDouble(string k) => Get<double>(k); public int GetInt(string k) => Get<int>(k); public string GetString(string k) => Get<string>(k) ?? ""; public bool GetBool(string k) => Get<bool>(k); public TagCompound GetCompound(string k) => Get<TagCompound>(k) ?? new();
			static string Safe(string s) => s.Replace("%", "%p").Replace(" ", "%s").Replace("\n", "%n"); static string Plain(string s) => s.Replace("%n", "\n").Replace("%s", " ").Replace("%p", "%");
			internal void Write(System.Text.StringBuilder b) { foreach (var x in all) { string k = Safe(x.Key); switch (x.Value) { case TagCompound c: b.Append("{ " + k + "\n"); c.Write(b); b.Append("}\n"); break; case double d: b.Append("d " + k + " " + d.ToString() + "\n"); break; case float f: b.Append("f " + k + " " + f.ToString() + "\n"); break; case int i: b.Append("i " + k + " " + i.ToString() + "\n"); break; case long l: b.Append("l " + k + " " + l.ToString() + "\n"); break; case bool t: b.Append("b " + k + " " + (t ? "1" : "0") + "\n"); break; case string s: b.Append("s " + k + " " + Safe(s) + "\n"); break; default: G.Warn("this is not kept: " + x.Key); break; } } }
			internal static TagCompound Read(string[] lines, ref int at) { var c = new TagCompound(); while (at < lines.Length) { var p = lines[at++].Split(' '); if (p[0] == "}") return c; if (p.Length < 2) continue; string k = Plain(p[1]); if (p[0] == "{") { c.all[k] = Read(lines, ref at); continue; } string v = p.Length > 2 ? p[2] : ""; N.Parse(v, out double d); c.all[k] = p[0] switch { "d" => d, "f" => (float)d, "i" => (int)d, "l" => (long)d, "b" => v == "1", _ => (object)Plain(v) }; } return c; }
		}
	}
}

// ---- What the port calls

static class Host
{
	/// More than there are kinds of items, those of mods too.
	public const int Kinds = 16000; public static Mod Own; public static readonly List<object> All = new(); public static string Hint; static readonly GameTime time = new() { ElapsedGameTime = TimeSpan.FromTicks(166667) }; static long ticks; static readonly List<ModSystem> systems = new(); static readonly List<ModPlayer> players = new(); static readonly List<GlobalNPC> npcs = new(); static readonly List<ModItem> items = new(); static readonly List<int> windows = new(), ranks = new(); static bool begun;
	/// Each of the mod's classes the game knows of: the mod itself first, then its settings.
	public static void Add(object o, string kind, string name)
	{
		if (o is SilkyUIFramework.Elements.BaseBody) { windows.Add(N.TypeOf(o)); ranks.Add(int.Parse(name)); return; } All.Add(o); switch (o) { case Mod m: Own = m; break; case ModSystem s: systems.Add(s); break; case ModPlayer p: players.Add(p); break; case GlobalNPC g: npcs.Add(g); break; case ModItem i: i.Called = name; i.Number = G.Number(0, name); i.Item = new Item(i.Number); items.Add(i); break; }
	}
	public static void Start()
	{
		foreach (object o in All) if (o is ModType t) t.Load(); Own.Load(); foreach (var s in systems) { s.OnModLoad(); s.OnLocalizationsLoaded(); } foreach (object o in All) if (o is ModType t) t.SetStaticDefaults(); Own.PostSetupContent(); foreach (var s in systems) s.PostSetupContent(); begun = true;
	}
	public static void Changed(object config) => ((Terraria.ModLoader.Config.ModConfig)config).OnChanged();
	public static int NumberOf(int of, string name) { int s = name.IndexOf('/'); if (s < 0) return G.Number(of, name); if (of == 0 && name.Substring(0, s) == Own.Name) foreach (var i in items) if (i.Name == name.Substring(s + 1)) return i.Number; return 0; }
	public static string PictureOfItem(int type) { foreach (var i in items) if (i.Number == type) return G.Picture(i.GetType().FullName.Substring(i.GetType().FullName.IndexOf('.') + 1).Replace(".", "/")); return null; }
	static readonly ModPlayer[][] parts = new ModPlayer[256][];
	public static ModPlayer[] PartsOf(int slot) { if (parts[slot] != null) return parts[slot]; var a = parts[slot] = new ModPlayer[players.Count]; for (int i = 0; i < a.Length; i++) { a[i] = (ModPlayer)G.MakeAgain(N.TypeOf(players[i])); a[i].Slot = slot; a[i].Initialize(); } return a; }

	/// Once a tick at the computer of one who plays, before the world's.
	public static void Tick() { if (!begun) return; ticks++; time.TotalGameTime = TimeSpan.FromTicks(ticks * 166667); if (On_Main.All != null) On_Main.All((_, _) => { }, Main.instance, time); }
	public static void PlayerStart(int p) { foreach (var x in PartsOf(p)) { if (p == Main.myPlayer) x.ProcessTriggers(null); x.PreUpdate(); } }
	public static void Enter(int p)
	{
		parts[p] = null; foreach (var x in PartsOf(p)) { string kept = G.Kept(p, x.Name); if (kept != "") { int at = 0; x.LoadData(TagCompound.Read(kept.Split('\n'), ref at)); } } foreach (var s in systems) s.OnWorldLoad(); foreach (var x in PartsOf(p)) x.OnEnterWorld();
		foreach (var t in Main.popupText) t.active = false; SilkyUIFramework.SilkyUISystem.Begin(windows, ranks);
	}
	public static void Save(int p) { foreach (var x in PartsOf(p)) { var t = new TagCompound(); x.SaveData(t); var b = new System.Text.StringBuilder(); t.Write(b); G.Keep(p, x.Name, b.ToString()); } }
	static ModItem Lying(int item) { int t = (int)G.Get(G.ITEM, item, G.Field(G.ITEM, "KIND")); foreach (var i in items) if (i.Number == t) { i.Item = Item.At(item); return i; } return null; }
	public static void ItemTick(int item) { float a = 0.1f, b = 7; Lying(item)?.Update(ref a, ref b); } public static int ItemRange(int p, int item, int range) { Lying(item)?.GrabRange(Main.Of(p), ref range); return range; }
	// The port's 0 is: vanilla does not pull it too.
	public static int ItemPull(int p, int item) => Lying(item) is { } i && i.GrabStyle(Main.Of(p)) ? 0 : 1; public static int ItemPickup(int p, int item) => Lying(item) is { } i && !i.OnPickup(Main.Of(p)) ? 0 : 1;
	public static void Killed(int slot)
	{
		var n = new NPC(slot); var l = new NPCLoot { All = new() }; foreach (var g in npcs) g.ModifyNPCLoot(n, l); var info = new Terraria.GameContent.ItemDropRules.DropAttemptInfo { npc = n, player = Main.LocalPlayer };
		foreach (var r in l.All) if (r is Terraria.GameContent.ItemDropRules.Rule u && (u.If == null || u.If.CanDrop(info)) && (u.Of <= u.One || G.Below(u.Of) < u.One)) { int k = u.Least + (u.Most > u.Least ? G.Below(u.Most - u.Least + 1) : 0); if (k > 0) G.Drop(n.Center.X, n.Center.Y, u.Item, k); }
	}
	public static void Draw(int p) { Hint = null; for (int i = 0; i < Main.popupText.Length; i++) if (Main.popupText[i].active) { Main.popupText[i].Go(i); if (Main.popupText[i].active) Main.popupText[i].Draw(); } SilkyUIFramework.SilkyUISystem.Run(time); if (Hint != null) G.Hint(Hint); }
	/// What a look for mistakes wants to see too: every window, open.
	public static int Windows() => SilkyUIFramework.SilkyUISystem.Bodies.Count;
}
