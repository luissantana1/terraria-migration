// Plan 75, 15b-5 on: vanilla's whole `Main.DoUpdateInWorld` with a character somebody controls; `trs_game`'s game_play_check repeats every tick.
//   STATE_SCENE=playing with STATE_DUMP_TICKS=load (tools/play-ticks.sh). The scene is in groups; a group starts from a written state.
// A line of DIR/calls.txt: kind, five numbers, then for a tick (I) what vanilla has after it.
//   I bits x y  one tick: the buttons held (bit = place in Keys), the pointer from the middle of the 1920 x 1080 view
//        then hashes: every random stream by name, players, NPCs, projectiles, items in the world
//   g slot type stack prefix  an item in the inventory     a slot type prefix  armour, accessories     q slot type  hooks, mounts, pets     s slot  the slot in hand
//   b type time  a buff     n type dx dy  an NPC beside the player     t x y  the player stands on this tile     z  everything around is cleared, the player is well
//   v what value  a value of Main or of the player     W  the state is written
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameInput;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

internal static class StatePlay
{
	internal static readonly string[] Keys = { "Up", "Down", "Left", "Right", "Jump", "Grapple", "SmartSelect", "SmartCursor", "QuickMount", "QuickHeal", "QuickMana", "Dash", "ArmorSetAbility", "Inventory", "Throw", "QuickBuff", "MouseLeft", "MouseRight" };
	private const int Up = 1, Down = 2, Left = 4, Right = 8, Jump = 16, Grapple = 32, Torch = 64, Smart = 128, Mount = 256, Dash = 2048, Ability = 4096, Throw = 16384, Use = 1 << 16, UseTile = 1 << 17;
	private static readonly Random Dice = new Random(int.Parse(Environment.GetEnvironmentVariable("STATE_SEED") ?? "12345"));
	/// STATE_STOP=N: the state is written before and after line N, and the scene ends.
	private static readonly int Stop = int.Parse(Environment.GetEnvironmentVariable("STATE_STOP") ?? "-1");
	private static readonly BindingFlags All = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static | BindingFlags.Instance;
	private static readonly System.Collections.IDictionary Streams = (System.Collections.IDictionary)typeof(Main).GetFields(All).First(f => f.FieldType.IsGenericType && f.FieldType == typeof(Dictionary<string, UnifiedRandom>)).GetValue(null);
	private static readonly Action Tick = (Action)Delegate.CreateDelegate(typeof(Action), Main.instance, typeof(Main).GetMethod("DoUpdateInWorld", All));
	private static readonly FieldInfo Inext = Rand("inext"), Seeds = Rand("SeedArray");
	private static FieldInfo Rand(string n) => typeof(UnifiedRandom).GetFields(All).First(f => f.Name.TrimStart('_').Equals(n, StringComparison.OrdinalIgnoreCase));
	/// A server has no lighting: here everything is always as bright as it can be, and `given::light` says the same.
	private sealed class Bright : Graphics.Light.ILightingEngine
	{
		public void Rebuild() { }
		public void AddLight(int x, int y, Vector3 color) { }
		public void ProcessArea(Rectangle area) { }
		public Vector3 GetColor(int x, int y) => Vector3.One;
		public void Clear() { }
	}
	private static Action _write;
	private static string _dir;
	private static bool _left, _right;
	private static int _group;

	internal static void Play(string dir, Player p, Action write)
	{
		_write = write; _dir = dir; StateScene.Begin(dir);
		Main.gameMenu = false; Main.netMode = int.Parse(Environment.GetEnvironmentVariable("STATE_MODE") ?? "0"); Main.myPlayer = 0; Main.ignoreErrors = false;
		Main.screenWidth = 1920; Main.screenHeight = 1080;
		Main.GameViewMatrix = new Graphics.SpriteViewMatrix(null); Main.GameViewMatrix.SetViewportOverride(new Microsoft.Xna.Framework.Graphics.Viewport(0, 0, 1920, 1080));
		typeof(Lighting).GetField("_activeEngine", All).SetValue(null, new Bright());
		typeof(Main).GetField("_achievements", All).SetValue(Main.instance, new Achievements.AchievementManager());
		// A server loads none; the player here is one at the computer, as in the linked host.
		int mode = Main.netMode; Main.netMode = 0; Initializers.AchievementInitializer.Load(); Main.netMode = mode;
		// The crafting window is the client's: no tile opens it here.
		for (int k = 0; k < TileID.Sets.DoesNotOpenCraftingMenuOnInteract.Length; k++) TileID.Sets.DoesNotOpenCraftingMenuOnInteract[k] = true;
		// No pictures: a gore has no size. Dust and gore live in the client; here they are gone after every tick, as in the native code.
		var none = typeof(GameContent.TextureAssets).GetField("Gore").GetValue(null) as Array; object empty = none.GetType().GetElementType().GetField("Empty").GetValue(null);
		for (int k = 0; k < none.Length; k++) none.SetValue(empty, k);
		// No fonts here: no floating texts (the native code only notes them).
		Main.showItemText = false; Swept();
		PlayerInput.Triggers.Initialize();
		Main.player[0] = p; p.whoAmI = 0; p.active = true; p.dead = false;
		p.Spawn(PlayerSpawnContext.SpawningIntoWorld); p.fallStart = (int)(p.position.Y / 16f);
		string[] parts = (Environment.GetEnvironmentVariable("STATE_PARTS") ?? "move,items,wear").Split(',');
		int size = int.Parse(Environment.GetEnvironmentVariable("STATE_SIZE") ?? "6");
		foreach (string part in parts)
			for (int n = 0; n < size; n++)
			{
				Written(); _group++;
				Call('z');
				switch (part) { case "move": Move(p); break; case "items": Items(p); break; case "wear": Wear(p); break; case "npcs": Npcs(p, n, size); break; default: throw new Exception("no part " + part); }
			}
		Written();
		Console.WriteLine("[SCENE] " + StateScene.Lines.Count + " lines, " + _group + " groups");
	}

	/// Walking, jumping, digging and building with the usual tools, near the start and in caves.
	private static void Move(Player p)
	{
		Place(_group % 2 == 1);
		int[] tools = { 3509, 3506, 3507, 8, 2, 9, 84, 1991, 50, 28, 109, 166, 3103, 4131 };
		for (int k = 0; k < tools.Length; k++) Call('g', k, tools[k], tools[k] is 8 or 2 or 9 or 28 or 166 ? 99 : 1);
		for (int k = 0; k < 30; k++)
		{
			Call('s', Dice.Next(10));
			int bits = (Dice.Next(3) switch { 0 => Left, 1 => Right, _ => 0 }) | (Dice.Next(4) == 0 ? Down : 0) | (Dice.Next(8) == 0 ? Up : 0) | (Dice.Next(6) == 0 ? Torch : 0) | (Dice.Next(6) == 0 ? Smart : 0) | (Dice.Next(6) == 0 ? Grapple : 0);
			int x = Dice.Next(-120, 121), y = Dice.Next(-90, 121); bool use = Dice.Next(4) != 0, tile = Dice.Next(5) == 0;
			int jump = Dice.Next(4) == 0 ? 0 : Dice.Next(5, 30);
			for (int t = 0; t < 25; t++) Input(bits & (t == 0 ? -1 : ~Smart) | (t < jump ? Jump : 0) | (use ? Use : 0) | (tile && t % 6 < 2 ? UseTile : 0), x, y);
		}
	}

	/// Every kind of item in hand by chance, used on a place near the player.
	private static void Items(Player p)
	{
		Place(_group % 2 == 1);
		int[] ammo = { 40, 97, 71, 283, 771, 23, 1261, 949, 1783, 1784, 1785, 169, 370, 3003 };
		for (int k = 0; k < 4; k++) Call('g', 54 + k, ammo[Dice.Next(ammo.Length)], 999);
		for (int k = 0; k < ammo.Length; k++) Call('g', 20 + k, ammo[k], 999);
		Call('s', 0); Call('v', 4, 400);
		for (int k = 0; k < 28; k++)
		{
			int type = Dice.Next(1, ItemID.Count);
			Call('g', 0, type, 30, Dice.Next(3) == 0 ? Dice.Next(1, PrefixID.Count) : 0);
			int x = Dice.Next(-160, 161), y = Dice.Next(-120, 121), bits = Dice.Next(5) switch { 0 => Left, 1 => Right, 2 => Jump, _ => 0 };
			bool alt = Dice.Next(5) == 0, hold = Dice.Next(2) == 0;
			for (int t = 0; t < 26; t++) Input(bits | (alt ? UseTile : hold || t % 8 < 3 ? Use : 0), x + (t > 13 ? 60 : 0), y);
		}
	}

	/// Armour, accessories, mounts, pets and buffs by chance, while the player moves.
	private static void Wear(Player p)
	{
		Place(_group % 2 == 1);
		Call('g', 0, new[] { 3507, 39, 95, 3069, 1309, 4672 }[Dice.Next(6)], 1); Call('g', 54, 40, 999); Call('g', 55, 97, 999); Call('s', 0);
		var wear = Enumerable.Range(1, ItemID.Count - 1).Select(t => { var i = new Item(); i.SetDefaults(t); return i; }).ToList();
		for (int k = 0; k < 12; k++)
		{
			for (int slot = 0; slot < 10; slot++)
			{
				var fit = wear.Where(i => slot == 0 ? i.headSlot > 0 : slot == 1 ? i.bodySlot > 0 : slot == 2 ? i.legSlot > 0 : i.accessory).ToList();
				if (k == 0 || Dice.Next(2) == 0) Call('a', slot, fit[Dice.Next(fit.Count)].type, 0);
			}
			var hooks = wear.Where(i => Main.projHook[i.shoot]).ToList(); var mounts = wear.Where(i => i.mountType >= 0).ToList(); var pets = wear.Where(i => i.buffType > 0 && (Main.vanityPet[i.buffType] || Main.lightPet[i.buffType])).ToList();
			Call('q', 4, hooks[Dice.Next(hooks.Count)].type); Call('q', 3, mounts[Dice.Next(mounts.Count)].type); Call('q', Dice.Next(2), pets[Dice.Next(pets.Count)].type);
			for (int b = 0; b < 4; b++) Call('b', Dice.Next(1, BuffID.Count), Dice.Next(20, 400));
			for (int r = 0; r < 4; r++)
			{
				int bits = (Dice.Next(3) switch { 0 => Left, 1 => Right, _ => 0 }) | (Dice.Next(4) == 0 ? Down : 0) | (Dice.Next(5) == 0 ? Up : 0); int x = Dice.Next(-300, 301), y = Dice.Next(-300, 100);
				bool dash = Dice.Next(3) == 0, hook = Dice.Next(3) == 0, mount = Dice.Next(4) == 0, able = Dice.Next(4) == 0, fly = Dice.Next(2) == 0;
				for (int t = 0; t < 16; t++) Input(bits | (fly || t % 8 < 4 ? Jump : 0) | (dash && t == 3 ? Dash : 0) | (hook && t < 4 ? Grapple : 0) | (mount && t == 1 ? Mount : 0) | (able && t < 3 ? Ability : 0) | (r % 2 == 0 ? Use : 0), x, y);
			}
		}
	}

	/// Every kind of NPC in turn, a few at a time, with a player who strikes back.
	private static void Npcs(Player p, int n, int size)
	{
		Place(_group % 2 == 1); Call('g', 0, 3507, 1); Call('s', 0); Call('v', 4, 400);
		for (int type = 1 + n; type < NPCID.Count; type += size)
		{
			Call('n', type, Dice.Next(-300, 301), Dice.Next(-200, 0));
			int bits = Dice.Next(3) switch { 0 => Left, 1 => Right, _ => 0 };
			for (int t = 0; t < 12; t++) Input(bits | (t < 6 ? Jump : 0) | Use, 40, 0);
			if (type % 5 == 0) Call('v', 5, 400);
		}
	}

	private static void Place(bool cave)
	{
		int x = Main.spawnTileX, y = Main.spawnTileY;
		for (int tries = 0; tries < 5000; tries++)
		{
			int i = cave ? Dice.Next(200, Main.maxTilesX - 200) : Main.spawnTileX + Dice.Next(-300, 301), j = cave ? Dice.Next((int)Main.worldSurface, Main.maxTilesY - 250) : 100;
			while (j < Main.maxTilesY - 100 && !WorldGen.SolidTile(i, j)) j++;
			if (!Collision.SolidTiles(i - 1, i + 1, j - 4, j - 1) && Main.tile[i, j - 1].liquid == 0) { x = i; y = j; break; }
		}
		Call('t', x, y);
	}

	private static void Input(int bits, int x, int y) => Call('I', bits, x, y);

	private static void Written() { if (Stop >= 0 && StateScene.Lines.Count != Stop && StateScene.Lines.Count != Stop + 2) { StateScene.Lines.Add("N 0 0 0 0"); return; } StateScene.Lines.Add("W 0 0 0 0"); _write(); File.WriteAllLines(Path.Combine(_dir, "calls.txt"), StateScene.Lines); }

	private static void Call(char kind, int a = 0, int b = 0, int c = 0, int d = 0)
	{
		if (Stop >= 0 && StateScene.Lines.Count == Stop) Written();
		string end = ""; StateScene.Now = $"{kind} {a} {b} {c} {d}"; Player p = Main.player[0];
		try
		{
			switch (kind)
			{
				case 'I': Held(p, a, b, c); Main.gameTimeCache = new GameTime(TimeSpan.FromSeconds((Main.GameUpdateCount + 1) / 60.0), TimeSpan.Zero); Tick(); Swept(); Mist(); break;
				case 'g': p.inventory[a].SetDefaults(b); if (d > 0) p.inventory[a].Prefix(d); p.inventory[a].stack = Math.Min(c, p.inventory[a].maxStack); break;
				case 'a': p.armor[a].SetDefaults(b); break;
				case 'q': p.miscEquips[a].SetDefaults(b); break;
				case 's': p.selectedItemState.Select(a); break;
				case 'b': p.AddBuff(a, b); break;
				case 'n': NPC.NewNPC(new EntitySource_Wiring(0, 0), (int)p.Center.X + b, (int)p.Center.Y + c, a); break;
				case 't': p.position = new Vector2(a * 16 + 8 - p.width / 2, b * 16 - p.height); p.velocity = Vector2.Zero; p.fallStart = b - 2; p.oldPosition = p.position; break;
				case 'z': Clear(p); break;
				case 'v':
					if (a == 0) Main.dayTime = b != 0; else if (a == 1) Main.time = b; else if (a == 2) Main.hardMode = b != 0; else if (a == 3) Main.bloodMoon = b != 0;
					else if (a == 4) { p.statLifeMax = b; p.statLife = b; p.statManaMax = 200; p.statMana = 200; } else if (a == 5) p.statLife = b;
					break;
			}
		}
		catch (Exception e) { end = " throws " + e.GetType().Name; if (Environment.GetEnvironmentVariable("STATE_TRACE") is string and not "") Console.WriteLine($"[SCENE] {StateScene.Lines.Count}: {kind} {a} {b} {c} {d}: {e}"); }
		StateScene.Lines.Add($"{kind} {a} {b} {c} {d}" + (kind == 'I' ? " " + Hashes() : "") + end);
		if (Stop < 0 || StateScene.Lines.Count < Stop + 2) return;
		Written();
		Console.Out.Flush();
		Environment.Exit(0);
	}

	/// A graveyard's mist is the last thing of a tick. It draws from a stream nobody seeded and from the tick's outer one, which is
	/// therefore seeded again after such a tick, here and in the checker.
	private static void Mist()
	{
		if (Main.player[0].ZoneGraveyard && ((Dictionary<string, UnifiedRandom>)typeof(Main).GetField("_rngs", All).GetValue(null)).TryGetValue("DoUpdateInWorld", out var outer)) outer.SetSeed((int)Main.GameUpdateCount);
	}

	private static void Swept() { foreach (Dust d in Main.dust) d.active = false; foreach (Gore g in Main.gore) g.active = false; foreach (CombatText t in Main.combatText) { t.active = true; t.lifeTime = 60; t.text = ""; } }

	private static void Clear(Player p)
	{
		Swept();
		foreach (NPC n in Main.npc) n.active = false;
		foreach (Projectile r in Main.projectile) r.active = false;
		foreach (WorldItem i in Main.item) i.TurnToAir();
		for (int k = 0; k < p.buffType.Length; k++) { p.buffType[k] = 0; p.buffTime[k] = 0; }
		foreach (Item i in p.armor.Concat(p.miscEquips).Concat(p.inventory)) i.TurnToAir();
		p.statLifeMax = 100; p.statLife = 100; p.dead = false; p.respawnTimer = 0; p.grapCount = 0; p.mount.Dismount(p);
	}

	private static void Held(Player p, int bits, int x, int y)
	{
		TriggersPack t = PlayerInput.Triggers; t.Reset();
		for (int k = 0; k < Keys.Length; k++) t.Current.KeyStatus[Keys[k]] = (bits >> k & 1) != 0;
		t.Update();
		Main.mouseX = 960 + x; Main.mouseY = 540 + y;
		Main.screenPosition = new Vector2((int)p.Center.X - 960, (int)p.Center.Y - 540);
		Main.mouseLeftRelease = !_left; Main.mouseRightRelease = !_right;
		_left = Main.mouseLeft = (bits & Use) != 0; _right = Main.mouseRight = (bits & UseTile) != 0;
		Main.blockMouse = false; p.mouseInterface = false;
	}

	private static ulong _h;
	private static void H(int v) => _h = (_h ^ (uint)v) * 1099511628211UL;
	private static void H(float v) => H(BitConverter.SingleToInt32Bits(v));
	private static void H(Entity e) { H(e.whoAmI); H(e.position.X); H(e.position.Y); H(e.velocity.X); H(e.velocity.Y); H(e.direction); H(e.width); H(e.height); H(e.wet ? 1 : 0); }
	private static ulong Done() { ulong r = _h; _h = 14695981039346656037UL; return r; }
	private static ulong Of(UnifiedRandom r) { Done(); H((int)Convert.ToInt64(Inext.GetValue(r))); foreach (int s in (int[])Seeds.GetValue(r)) H(s); return Done(); }

	private static string Hashes()
	{
		var s = new System.Text.StringBuilder("main=" + ((uint)Of(Main.rand)).ToString("x"));
		foreach (string k in Streams.Keys.Cast<string>().OrderBy(k => k, StringComparer.Ordinal)) s.Append(' ').Append(k.Replace(' ', '_')).Append('=').Append(((uint)Of((UnifiedRandom)Streams[k])).ToString("x"));
		Player p = Main.player[0]; H(p);
		foreach (int v in new[] { p.statLife, p.statMana, p.itemAnimation, p.itemTime, p.selectedItem, p.lifeRegen, p.statDefense, p.immuneTime, p.fallStart, p.mount.Type, p.mount._frame, p.inventory[p.selectedItem].type, p.inventory[p.selectedItem].stack, p.dead ? 1 : 0, p.breath, p.jump }) H(v);
		H(p.itemRotation); H(p.itemLocation.X); H(p.itemLocation.Y); H(p.wingTime); H(p.gravity); H(p.maxRunSpeed); H(p.runAcceleration); for (int k = 0; k < p.buffType.Length; k++) { H(p.buffType[k]); H(p.buffTime[k]); }
		s.Append(" players=" + ((uint)Done()).ToString("x"));
		foreach (NPC n in Main.npc) if (n.active) { H(n); H(n.type); H(n.life); H(n.target); foreach (float a in n.ai) H(a); foreach (float a in n.localAI) H(a); H(n.frame.Y); H(n.rotation); H((float)n.frameCounter); }
		s.Append(" npcs=" + ((uint)Done()).ToString("x"));
		foreach (Projectile r in Main.projectile) if (r.active) { H(r); H(r.type); H(r.timeLeft); H(r.damage); H(r.knockBack); foreach (float a in r.ai) H(a); foreach (float a in r.localAI) H(a); H(r.rotation); H(r.frame); }
		s.Append(" projectiles=" + ((uint)Done()).ToString("x"));
		foreach (WorldItem i in Main.item) if (i.active) { H(i); H(i.inner.type); H(i.inner.stack); H(i.inner.prefix); }
		return s.Append(" items=" + ((uint)Done()).ToString("x")).ToString();
	}
}
