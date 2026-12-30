// A mod made of code only, written for the test: what is dug with the key held takes its neighbours of the same kind with it. `Checks` runs before
// everything else and asks for a place that is not there when something counts differently from C#.
using Microsoft.Xna.Framework.Graphics; using Terraria.Localization; using Terraria.UI; using System; using System.Collections.Generic; using System.ComponentModel; using System.IO; using System.Linq; using Microsoft.Xna.Framework; using Microsoft.Xna.Framework.Input; using Terraria; using Terraria.GameInput; using Terraria.ID; using Terraria.ModLoader; using Terraria.ModLoader.Config;

namespace CodeTest
{
	public enum Say : byte { Dug, Hello }
	public class CodeTest : Mod
	{
		public static CodeTest Instance; public override void Load() { Instance = this; } public override void Unload() { Instance = null; }
		public override void HandlePacket(BinaryReader reader, int whoAmI)
		{
			switch ((Say)reader.ReadByte())
			{
				case Say.Dug: int x = reader.ReadInt32(), y = reader.ReadInt32(); string by = reader.ReadString(); if (Main.netMode == 2) { ModPacket p = GetPacket(); p.Write((byte)0); p.Write(x); p.Write(y); p.Write(by); p.Send(-1, whoAmI); } else Main.NewText($"{by} dug at {x}, {y}", Color.Orange); break;
			}
		}
	}
	public class Rules : ModConfig
	{
		public override ConfigScope Mode => ConfigScope.ServerSide;
		[Header("Digging")] [DefaultValue(40)] [Range(1, 200)] public int MostTiles; [DefaultValue(true)] public bool Tell { get; set; } [DefaultValue(0.5f)] [Range(0f, 2f)] [Increment(0.25f)] public float Pace; public enum Shape { Square, OnlyCross } [Header("$Mods.CodeTest.Configs.Rules.Headers.What")] public Shape Reach; public Rules() { Reach = Shape.OnlyCross; } public List<int> Never = new List<int> { 21, 26 };
		public List<TileDefinition> Ores { get; set; } = new List<TileDefinition> { new TileDefinition(TileID.Copper), new TileDefinition("Terraria/Tin"), new TileDefinition(TileID.Iron) }; public List<ItemDefinition> Gifts = new();
	}
	public class Keys2 : ModSystem
	{
		public static ModKeybind Dig { get; private set; } public override void Load() { Dig = KeybindLoader.RegisterKeybind(Mod, "DigVein", Keys.G); }
		private int ticks; public override void PostUpdateEverything() { ticks++; if (ticks % 600 == 0) Digger.Seen.Clear(); }
	}
	public class Spot { public Point At; public int Far { get; set; } = 1; public Spot Next; public Spot(Point at, int far) { At = at; Far = far; } public int Sum() => At.X + At.Y + Far + (Next?.Sum() ?? 0); }
	public struct Pair { public int A, B; public int Both => A + B; }
	public class Digger : ModPlayer
	{
		private readonly Queue<Point> todo = new Queue<Point>(); private bool busy; private int kind = -1; public static readonly HashSet<Point> Seen = new HashSet<Point>(); private string last = "nothing";
		private static Rules Set => ModContent.GetInstance<Rules>();
		public void Start(int x, int y, int type) { if (busy || Set.Never.Exists(n => n == type) || Set.Ores.Count > 0 && !Set.Ores.Exists(t => t.Type == type) || Set.Gifts.Count > 3) return; busy = true; kind = type; todo.Clear(); Seen.Clear(); Around(new Point(x, y)); }
		private void Around(Point p)
		{
			for (int i = -1; i <= 1; i++) for (int j = -1; j <= 1; j++)
			{
				if (Set.Reach == Rules.Shape.OnlyCross && i != 0 && j != 0) continue; Point n = new Point(p.X + i, p.Y + j);
				if (Seen.Count < Set.MostTiles && WorldGen.InWorld(n.X, n.Y, 10) && Framing.GetTileSafely(n) is var t && t.HasTile && t.TileType == kind && Seen.Add(n)) todo.Enqueue(n);
			}
		}
		public override void PostUpdate()
		{
			if (!busy) return;
			if (!todo.TryDequeue(out Point p)) { busy = false; last = Seen.Count + " of " + kind; if (Set.Tell && Player.whoAmI == Main.myPlayer) Main.NewText($"Dug {last}", Color.Green); return; }
			WorldGen.KillTile(p.X, p.Y); if (Main.netMode != 0) NetMessage.SendData(17, -1, -1, null, 0, p.X, p.Y); Around(p);
			if (Main.netMode == 1) { ModPacket m = Mod.GetPacket(); m.Write((byte)Say.Dug); m.Write(p.X); m.Write(p.Y); m.Write(last); m.Send(); }
		}
		public override void ProcessTriggers(TriggersSet t) { if (Keys2.Dig.JustPressed) Main.NewText("Digging veins", Color.Yellow); }
	}
	public class Dug : GlobalTile
	{
		public override void KillTile(int i, int j, int type, ref bool fail, ref bool effectOnly, ref bool noItem) { if (fail || effectOnly || Main.netMode == 2 || !Keys2.Dig.Current || !TileID.Sets.Ore[type]) return; Main.LocalPlayer.GetModPlayer<Digger>()?.Start(i, j, type); }
		public override void NearbyEffects(int i, int j, int type, bool closer) { if (type == 215 && closer) Main.LocalPlayer.AddBuff(2, 10); }
	}
	public class Counted : GlobalNPC { public override bool InstancePerEntity => true; private int age; private List<int> lives = new(); public override void PostAI(NPC npc) { if (npc.lifeMax < -5) throw new System.InvalidOperationException("no life"); if (++age % 60 == 0) lives.Add(npc.life); if (lives.Count > 5) lives.RemoveAt(0); } }
	public class Where : ModCommand { public override string Command => "where"; public override CommandType Type => CommandType.Chat; public override void Action(CommandCaller caller, string input, string[] args) { caller.Reply(args.Length > 0 ? string.Join("-", args).ToUpper() : $"{(int)(caller.Player.Center.X / 16f)}"); } }
	/// One of each there is; which answers shows only when it runs.
	public abstract class Dial : ModType { public int Turned; public abstract string Says { get; } public virtual int Worth => 1; public virtual bool On { get; set; } public virtual void Turn(int by) => Turned += by; public bool Is<T>() where T : Dial => this is T; }
	public class Plain : Dial { public override string Says => "Plain"; }
	public class Double : Dial { private bool on = true; public override string Says => "Double"; public override int Worth => base.Worth + 4; public override bool On { get => on; set => on = !value; } public override void Turn(int by) => base.Turn(by * 2); }
	public class Dials : ModSystem
	{
		public static List<Dial> All; private static int shown;
		public override void Load()
		{
			All = new List<Dial> { ModContent.GetInstance<Plain>(), ModContent.GetInstance<Double>() }; foreach (var d in All) d.Turn(3); All[0].On = true; All[1].On = true;
			if (All[0].Turned != 3 || All[1].Turned != 6 || All.Sum(d => d.Worth) != 6 || !All[0].On || All[1].On || !All[1].Is<Double>() || All[0].Is<Double>() || All[1].Says != "Double" || All[0] != ModContent.GetInstance<Plain>()) All = null;
			if (Language.GetText("Mods.CodeTest.UI.Dial").Format(All[1].Says, 7) != "Double turned by 7") All = null;
		}
		public override void ModifyInterfaceLayers(List<GameInterfaceLayer> layers) { layers.Insert(0, new LegacyGameInterfaceLayer("The dials", () => { Draw(Main.spriteBatch); return true; }, InterfaceScaleType.UI)); }
		private static void Draw(SpriteBatch b)
		{
			var pic = ModContent.Request<Texture2D>("CodeTest/UI/Dial").Value; var at = new Vector2(Main.screenWidth - 100f, 100f); shown++; b.Draw(pic, at, null, Color.White * 0.5f, shown * 0.1f, new Vector2(pic.Width, pic.Height) * 0.5f, 2f, SpriteEffects.None, 0f);
			if (Vector2.Distance(Main.MouseScreen, at) < 20f) { Main.instance.MouseText(Language.GetText("Mods.CodeTest.UI.Dial").Format(All[0].Says, shown)); if (Main.mouseLeft && Main.mouseLeftRelease) All[0].Turn(1); }
		}
	}
	/// Filled before anything runs, by its static constructor.
	public static class Early { public static readonly int[] Kinds; public static int Sum; static Early() { Kinds = new[] { 3, 4 }; foreach (int k in Kinds) Sum += k; } }
	public class Hurt : ModPlayer
	{
		private int slow = (Main.maxTilesX > 0 ? 2 : 3);
		public override void UpdateBadLifeRegen() { int lost = 0; Lose(Player.statLife > 0, 2); Lose(Player.statLife < 0, 100); Player.lifeRegen -= lost; void Lose(bool so, int much) { if (!so) return; lost += much * slow; } }
	}
	/// Every `Load` comes before the first `OnModLoad`, whatever the classes are called.
	public class After : ModSystem { public override void OnModLoad() { Before.All.Add(2); } }
	public class Before : ModSystem { public static List<int> All; public override void Load() { All = new List<int> { 1 }; } }
	public class Checks : ModSystem
	{
		private static readonly int[] none = new int[0]; private static void Is(bool so, int which) { if (!so) none[which] = 1; }
		public override void Load()
		{
			var set = new HashSet<int> { 5, 3, 9, 1 }; set.Remove(3); set.Add(7); Is(string.Join(",", set.Select(n => n.ToString()).ToArray()) == "5,7,9,1", 1); Is(!set.Add(9) && set.Contains(1), 2);
			var d = new Dictionary<string, int> { ["a"] = 1, ["b"] = 2 }; d["c"] = 3; d["a"] += 10; Is(d.TryGetValue("a", out int a) && a == 11 && !d.ContainsKey("z"), 3); int sum = 0; foreach (var pair in d) sum = sum * 3 + pair.Value; Is(sum == 108, 4);
			var l = new List<int> { 4, 2, 8 }; l.Sort(); l.Insert(1, 6); l.RemoveAll(n => n == 8); Is(l.Count == 3 && l[1] == 6 && l.IndexOf(4) == 2 && l.Where(n => n > 2).Sum() == 10, 5); var same = l; same.Add(1); Is(l.Count == 4, 6);
			string s = null; Is(string.IsNullOrEmpty(s) && (s ?? "x") == "x" && "Tile Ore".StartsWith("Tile") && "abc".Substring(1) == "bc", 7); Is($"{1.5f} {true} {-3} {0.1 + 0.2:F2}" == "1.5 True -3 0.30", 8);
			var one = new Spot(new Point(1, 2), 3); var two = new Spot(new Point(4, 5), 6) { Next = one }; two.At.X = 7; one.Far += 1; Is(two.Sum() == 25 && one.Next == null, 9); Pair p = new Pair { A = 2 }; Pair q = p; q.B = 5; Is(p.Both == 2 && q.Both == 7, 10);
			int kind = 2; string name = kind switch { 1 => "one", 2 or 3 => "some", _ => "many" }; Is(name == "some", 11); var st = new Stack<int>(); st.Push(1); st.Push(2); Is(st.Pop() == 2 && st.Peek() == 1, 12); var grid = new int[3]; grid[1] = 5; grid[1]++; Is(grid.Sum() == 6 && grid.Length == 3, 13); byte b = 250; b += 10; Is(b == 4, 14);
			var ores = ModContent.GetInstance<Rules>().Ores; Is(ores.Count == 3 && ores[1].Type == TileID.Tin, 15); ores.Add(new TileDefinition(TileID.Gold)); var again = ModContent.GetInstance<Rules>().Ores; Is(again.Count == 4 && again.Exists(t => t.Type == TileID.Gold), 16); again.RemoveAll(t => t.Type == TileID.Gold); Is(ores.Count == 3, 17);
			int left = 10; Take(3); Take(20); Is(left == 7 && Twice(4) == 8 && Twice(-1) == 0, 18); void Take(int n) { if (n > left) return; left -= n; } int Twice(int n) { for (int i = 0; i < 3; i++) if (n < i) return 0; return n * 2; } Is(Early.Kinds.Length == 2 && Early.Sum == 7, 19);
		}
	}
}
