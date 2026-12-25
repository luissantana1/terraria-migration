using Terraria.GameContent;
using Terraria.GameContent.Events;
// Plan 75, 15b-5 on: vanilla's whole `Main.DoUpdateInWorld` with a character somebody controls; `trs_game`'s game_play_check repeats every tick.
//   STATE_SCENE=playing with STATE_DUMP_TICKS=load (tools/play-ticks.sh). The scene is in groups; a group starts from a written state.
// A line of DIR/calls.txt: kind, five numbers, then for a tick (I) what vanilla has after it.
//   I bits x y  one tick: the buttons held (bit = place in Keys), the pointer from the middle of the 1920 x 1080 view
//        then hashes: every random stream by name, players, NPCs, projectiles, items in the world
//   g slot type stack prefix  an item in the inventory     a slot type prefix  armour, accessories     q slot type  hooks, mounts, pets     s slot  the slot in hand
//   b type time  a buff     n type dx dy  an NPC beside the player     t x y  the player stands on this tile     z  everything around is cleared, the player is well
//   u kind a b c  a click (StateClicks.cs)     r first count  messages arrive (StateWire.cs)     m type seed shape text  one message goes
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
	private static readonly FieldInfo MountFrame = typeof(Mount).GetField("_frame", Recorder.All);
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
	/// STATE_MODE=2: the player sits at another computer; this one is the server and has no player of its own.
	private static bool Remote => Main.netMode == 2;
	private static bool _left, _right;
	private static int _group;

	internal static void Play(string dir, Player p, Action write)
	{
		_write = write; _dir = dir; StateScene.Begin(dir);
		Main.gameMenu = false; Main.netMode = int.Parse(Environment.GetEnvironmentVariable("STATE_MODE") ?? "0"); Main.myPlayer = Remote ? 255 : 0; Main.ignoreErrors = false;
		// As `Netplay.InitializeServer` leaves them, and a player who has joined. StateWire.cs writes down what is sent.
		for (int k = 0; k < 256; k++) { Netplay.Clients[k].Reset(); Netplay.Clients[k].Id = k; }
		StateWire.Begin(dir);
		Main.screenWidth = 1920; Main.screenHeight = 1080;
		Main.GameViewMatrix = new Graphics.SpriteViewMatrix(null); Main.GameViewMatrix.SetViewportOverride(new Microsoft.Xna.Framework.Graphics.Viewport(0, 0, 1920, 1080));
		typeof(Lighting).GetField("_activeEngine", All).SetValue(null, new Bright());
		typeof(Main).GetField("_achievements", All).SetValue(Main.instance, new Achievements.AchievementManager());
		// A server loads none; the player here is one at the computer, as in the linked host.
		int mode = Main.netMode; Main.netMode = 0; Initializers.AchievementInitializer.Load(); Main.netMode = mode;
		// A client has made this screen by now, a server never does: `CurrentState == BestiaryUI` would be true with both null, and no tile could be used.
		Main.BestiaryUI = (GameContent.UI.States.UIBestiaryTest)System.Runtime.Serialization.FormatterServices.GetUninitializedObject(typeof(GameContent.UI.States.UIBestiaryTest));
		// The crafting window is the client's: no tile opens it here.
		for (int k = 0; k < TileID.Sets.DoesNotOpenCraftingMenuOnInteract.Length; k++) TileID.Sets.DoesNotOpenCraftingMenuOnInteract[k] = true;
		// The skies are the client's: events only switch these on and off.
		foreach (string n in new[] { "Slime", "Party", "Lantern", "Martian", "CreditsRoll", "Ambience" }) Terraria.Graphics.Effects.SkyManager.Instance[n] = new NoSky();
		// No pictures: a gore has no size. Dust and gore live in the client; here they are gone after every tick, as in the native code.
		var none = typeof(GameContent.TextureAssets).GetField("Gore").GetValue(null) as Array; object empty = none.GetType().GetElementType().GetField("Empty").GetValue(null);
		for (int k = 0; k < none.Length; k++) none.SetValue(empty, k);
		foreach (FieldInfo f in typeof(GameContent.TextureAssets).GetFields().Where(f => f.FieldType == empty.GetType() && f.GetValue(null) == null)) f.SetValue(null, empty);
		PlayerInput.CacheOriginalScreenDimensions();
		// No fonts here: no floating texts (the native code only notes them).
		Main.showItemText = false; Swept();
		PlayerInput.Triggers.Initialize();
		Main.player[0] = p; p.whoAmI = 0; p.active = true; p.dead = false;
		// (In mode 1 this would note the server's address for the menu; there is none.)
		int joined = Main.netMode; if (joined == 1) Main.netMode = 0;
		p.Spawn(PlayerSpawnContext.SpawningIntoWorld); Main.netMode = joined; p.fallStart = (int)(p.position.Y / 16f);
		string[] parts = (Environment.GetEnvironmentVariable("STATE_PARTS") ?? "move,items,wear").Split(',');
		int size = int.Parse(Environment.GetEnvironmentVariable("STATE_SIZE") ?? "6");
		foreach (string part in parts)
			for (int n = 0; n < size; n++)
			{
				Written(); _group++;
				Call('z');
				switch (part) { case "move": Move(p); break; case "items": Items(p); break; case "wear": Wear(p); break; case "npcs": Npcs(p, n, size); break; case "sets": Sets(p, n, size); break; case "receive": Receive(n, size); break; case "wire": Messages(n, size); break; case "fights": Fights(p, n, size); break; case "shots": Shots(p, n, size); break; case "events": Events(p, n, size); break; case "all": Everything(p, n, size); break; case "clicks": Place(false); StateClicks.Scene(p, n, size, Dice, (k, a, b, c, d) => Call(k, a, b, c, d), t => { for (int k = 0; k < t; k++) Input(0, 40, 0); }); break; default: throw new Exception("no part " + part); }
			}
		Written();
		// The achievements' file as vanilla writes it, for the native reader and writer.
		AchievementsFile(Path.Combine(dir, "achievements.dat"));
		Console.WriteLine("[SCENE] " + StateScene.Lines.Count + " lines, " + _group + " groups");
	}

	/// Every message by itself, with numbers that name players, items, chests or tiles, and a player who joins and leaves.
	private static void Messages(int n, int size)
	{
		Call('z'); Place(n % 2 == 1); Call('g', 0, 757, 1); Call('g', 1, 3507, 1, 81); Call('b', 1, 600); Call('b', 24, 300);
		foreach (int k in new[] { 1, 21, 17, 50, 113 }) Call('n', k, Dice.Next(-300, 300), -100);
		foreach (int k in new[] { 1, 954, 504, 226 }) Call('p', k, Dice.Next(-60, 60), -40, 10);
		for (int k = 0; k < 40; k++) Input(k % 2 == 0 ? Use : 0, 100, 0);
		for (int type = 1; type <= MessageID.Count; type++)
		{
			for (int shape = 0; shape < 5; shape++) for (int k = 0; k < 3; k++) if (type is not (2 or 82)) Call('m', type, Dice.Next(1 << 30), shape, Dice.Next(4));
			if (type % 10 == 0) Input(0, 40, 0);
		}
		for (int k = 0; k < 6; k++) { Call('m', 1000 + k % 3, Dice.Next(1 << 30), 0, 0); Input(0, 40, 0); }
	}

	/// What another recording sent (StateWire.cs) arrives here: `size` stretches of it, STATE_LINES calls each, with a tick after every one.
	private static void Receive(int n, int size)
	{
		int all = StateWire.Batches.Count, many = Math.Min(all / size, int.Parse(Environment.GetEnvironmentVariable("STATE_LINES") ?? "1500"));
		for (int k = 0; k < many; k++) { var b = StateWire.Batches[n * (all / size) + k]; Call('r', b.first, b.count); Input(0, 40, 0); }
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

	/// Every armour set with a bonus, in a fight: each kind of weapon in turn, the ability key, dashes, and now and then a loss of life.
	private static void Sets(Player p, int n, int size)
	{
		int[] arms = { 3507, 98, 39, 744, 1553, 1309, 3069 };
		for (int i = n, k = 0; i < ArmorSetBonuses.All.Count; i += size, k++)
		{
			if (k % 6 == 0) { Call('z'); Place(k % 12 == 6); Call('g', 54, 97, 999); Call('g', 55, 40, 999); for (int w = 0; w < arms.Length; w++) Call('g', w, arms[w], 1); Call('s', 0); }
			var set = ArmorSetBonuses.All[i];
			for (int slot = 0; slot < 3; slot++) Call('a', slot, slot == 0 ? set.Head : slot == 1 ? set.Body : set.Legs, 0);
			Call('v', 4, 400);
			for (int r = 0; r < 7; r++)
			{
				Call('s', r); if (r % 3 == 0) Call('n', Dice.Next(4) switch { 0 => 3, 1 => 21, 2 => 77, _ => 1 }, Dice.Next(-200, 201), Dice.Next(-120, 0));
				int bits = Dice.Next(4) switch { 0 => Left, 1 => Right, _ => 0 }, x = Dice.Next(-250, 251), y = Dice.Next(-120, 41); bool dash = Dice.Next(3) == 0, able = Dice.Next(2) == 0;
				for (int t = 0; t < 34; t++) Input(bits | (t % 20 < 8 && r % 2 == 0 ? Jump : 0) | (dash && t == 3 ? Dash : 0) | (able && t < 3 ? Ability : 0) | (able && t is 10 or 14 ? Down : 0) | (r != 5 ? Use : 0), x, y);
				if (r == 3) Call('v', 5, 120);
			}
			Call('c');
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

	/// Every kind of NPC in a long fight, by day and by night, with a gun, a sword and a staff.
	private static void Fights(Player p, int n, int size)
	{
		int[] arms = { 98, 3507, 1553, 39, 4672, 744 };
		for (int type = 1 + n, k = 0; type < NPCID.Count; type += size, k++)
		{
			if (k % 6 == 0) { Call('z'); Place(k % 12 == 6); Call('g', 54, 97, 999); Call('g', 55, 40, 999); for (int i = 0; i < arms.Length; i++) Call('g', i, arms[i], 1); Call('s', 0); }
			Call('v', 0, Dice.Next(2)); Call('v', 1, Dice.Next(20000)); Call('v', 2, Dice.Next(2)); Call('v', 4, 400);
			Call('n', type, Dice.Next(-300, 301), Dice.Next(-200, 0));
			for (int r = 0; r < 8; r++)
			{
				Call('s', Dice.Next(arms.Length)); Call('v', 5, 400);
				int bits = Dice.Next(3) switch { 0 => Left, 1 => Right, _ => 0 } | (Dice.Next(6) == 0 ? Down : 0), x = Dice.Next(-300, 301), y = Dice.Next(-200, 101);
				for (int t = 0; t < 30; t++) Input(bits | (t % 20 < 10 ? Jump : 0) | (r % 4 != 3 ? Use : 0), x, y);
			}
			Call('c');
		}
	}

	/// Every kind of projectile, shot by the player.
	private static void Shots(Player p, int n, int size)
	{
		for (int type = 1 + n, k = 0; type < ProjectileID.Count; type += size, k++)
		{
			if (k % 8 == 0) { Call('z'); Place(k % 16 == 8); Call('g', 0, 3507, 1); Call('s', 0); Call('v', 4, 400); }
			if (k % 4 == 0) Call('n', Dice.Next(1, 4), Dice.Next(-200, 201), -60);
			Call('v', 5, 400); Call('p', type, Dice.Next(-90, 91), Dice.Next(-90, 41), 20);
			int bits = Dice.Next(4) switch { 0 => Left, 1 => Right, 2 => Jump, _ => 0 };
			for (int t = 0; t < 70; t++) Input(bits, Dice.Next(-300, 301), Dice.Next(-200, 101));
			Call('c');
		}
	}

	/// Every kind of item in turn, used.
	private static void Everything(Player p, int n, int size)
	{
		int[] ammo = { 40, 97, 71, 283, 771, 23, 1261, 949, 1783, 1784, 1785, 169, 370, 3003 };
		for (int type = 1 + n, k = 0; type < ItemID.Count; type += size, k++)
		{
			if (k % 20 == 0) { Call('z'); Place(k % 40 == 20); for (int i = 0; i < 4; i++) Call('g', 54 + i, ammo[Dice.Next(ammo.Length)], 999); for (int i = 0; i < ammo.Length; i++) Call('g', 20 + i, ammo[i], 999); Call('s', 0); Call('v', 4, 400); }
			Call('g', 0, type, 30, Dice.Next(3) == 0 ? Dice.Next(1, PrefixID.Count) : 0);
			int x = Dice.Next(-160, 161), y = Dice.Next(-120, 121), bits = Dice.Next(5) switch { 0 => Left, 1 => Right, 2 => Jump, _ => 0 };
			for (int t = 0; t < 34; t++) Input(bits | (t < 26 ? t % 13 < 11 ? Use : 0 : t % 4 < 2 ? UseTile : 0), x + (t > 13 ? 60 : 0), y);
		}
	}

	/// The events by day and by night, each with a player who fights, and then a few quick days.
	private static void Events(Player p, int n, int size)
	{
		int[,] all = { { 0, 1, 1 }, { 0, 2, 1 }, { 0, 3, 1 }, { 0, 4, 1 }, { 1, 0, 0 }, { 2, 0, 0 }, { 4, 0, 0 }, { 5, 0, 1 }, { 6, 0, 1 }, { 7, 0, 1 }, { 8, 0, 1 }, { 9, 0, 1 }, { 10, 0, 0 }, { 11, 1, 1 }, { 11, 2, 1 }, { 11, 3, 0 }, { 12, 0, 0 }, { 13, 0, 1 }, { 14, 0, 1 }, { 15, 0, 1 }, { 16, 0, 1 }, { 18, 1, 0 }, { 19, 1, 0 }, { 20, 0, 0 }, { 20, 0, 1 }, { 20, 0, 0 } };
		int[] arms = { 98, 3507, 1553, 39, 4672, 744 };
		for (int k = n; k < all.GetLength(0); k += size)
		{
			Call('z'); Call('c'); Place(false); Call('g', 54, 97, 999); Call('g', 55, 40, 999); for (int i = 0; i < arms.Length; i++) Call('g', i, arms[i], 1);
			Call('v', 0, all[k, 2]); Call('v', 1, 1000); Call('v', 2, Dice.Next(2)); Call('v', 4, 400); Call('v', 5, 400);
			Call('e', all[k, 0], all[k, 1]);
			for (int r = 0; r < 50; r++)
			{
				if (r % 3 == 0) Call('v', 5, 400);
				Call('s', Dice.Next(arms.Length));
				int bits = Dice.Next(3) switch { 0 => Left, 1 => Right, _ => 0 }, x = Dice.Next(-300, 301), y = Dice.Next(-200, 101);
				for (int t = 0; t < 30; t++) Input(bits | (t % 20 < 10 ? Jump : 0) | Use, x, y);
			}
			// The event's end: time runs sixty times as fast to the next change of day and night.
			Call('v', 4, 400); Call('e', 20, 0);
			for (int t = 0; t < 900; t++) { if (t % 60 == 0) Call('v', 5, 400); Input(0, 40, 0); }
		}
	}

	private static void Event(Player p, int kind, int with)
	{
		switch (kind)
		{
			case 0: Main.StartInvasion(with); Main.invasionX = Main.spawnTileX; break;
			case 1: Main.startPumpkinMoon(); break;
			case 2: Main.startSnowMoon(); break;
			case 4: Main.bloodMoon = true; break;
			case 5: Main.eclipse = true; break;
			case 6: Main.StartSlimeRain(); break;
			case 7: Main.StartRain(); break;
			case 8: typeof(Sandstorm).GetMethod("StartSandstorm", BindingFlags.Static | BindingFlags.NonPublic).Invoke(null, null); break;
			case 9: BirthdayParty.ToggleManualParty(); break;
			case 10: LanternNight.ToggleManualLanterns(); break;
			case 11: NPC.NewNPC(new EntitySource_Wiring(0, 0), (int)p.Center.X, (int)p.Center.Y, 548); DD2Event.StartInvasion(with); break;
			case 12: WorldGen.dropMeteor(); break;
			case 13: WorldGen.TriggerLunarApocalypse(); break;
			case 14: CultistRitual.TrySpawning((int)(p.Center.X / 16f), (int)(p.Center.Y / 16f), true); break;
			case 15: WorldGen.SpawnTravelNPC(); break;
			case 16: CreditsRollEvent.SetRemainingTimeDirect(700); break;
			case 18: Main.halloween = with != 0; break;
			case 19: Main.xMas = with != 0; break;
			case 20: if (Main.dayTime) Main.fastForwardTimeToDusk = true; else Main.fastForwardTimeToDawn = true; break;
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
		// NPCs and events are the server's: at a player's computer they arrive, here they are made as a server would.
		int mode = Main.netMode; if (mode == 1 && (kind is 'n' or 'e')) Main.netMode = 0;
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
				case 'p': Projectile.NewProjectile(new EntitySource_Wiring(0, 0), p.Center.X, p.Center.Y - 30f, b / 10f, c / 10f, a, d, 2f, 0); break;
				case 'e': Event(p, a, b); break;
				case 'r': end = StateWire.Arrive(a, b); break;
				case 'm': StateWire.Message(a, b, c, d); break;
				case 'u': StateClicks.Run(p, a, b, c, d); if (Traced) Console.WriteLine($"[SCENE] said {StateScene.Lines.Count}: {Main.npcChatText}"); break;
				case 'c': foreach (NPC x in Main.npc) x.active = false; foreach (Projectile x in Main.projectile) x.active = false; break;
				case 't': p.position = new Vector2(a * 16 + 8 - p.width / 2, b * 16 - p.height); p.velocity = Vector2.Zero; p.fallStart = b - 2; p.oldPosition = p.position; break;
				case 'z': Clear(p); break;
				case 'v':
					if (a == 0) Main.dayTime = b != 0; else if (a == 1) Main.time = b; else if (a == 2) Main.hardMode = b != 0; else if (a == 3) Main.bloodMoon = b != 0;
					else if (a == 4) { p.statLifeMax = b; p.statLife = b; p.statManaMax = 200; p.statMana = 200; } else if (a == 5) p.statLife = b;
					break;
			}
		}
		catch (Exception e) { end = " throws " + e.GetType().Name; if (Traced) Console.WriteLine($"[SCENE] {StateScene.Lines.Count}: {kind} {a} {b} {c} {d}: {e}"); }
		Main.netMode = mode;
		StateWire.Sent(StateScene.Lines.Count);
		StateScene.Lines.Add($"{kind} {a} {b} {c} {d}" + (kind is 'I' or 'r' ? " " + Hashes() : kind == 'u' ? " " + Holding() : "") + end);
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

	/// What the player's message 13 brings the server (`MessageBuffer.GetData`), as far as a hand makes it.
	private static void Told(Player p, int bits, int x)
	{
		p.releaseDash |= !p.controlDash;
		p.controlUp = (bits & Up) != 0; p.controlDown = (bits & Down) != 0; p.controlLeft = (bits & Left) != 0; p.controlRight = (bits & Right) != 0; p.controlJump = (bits & Jump) != 0;
		p.controlUseItem = (bits & Use) != 0; p.controlUseTile = (bits & UseTile) != 0; p.controlDash = (bits & Dash) != 0; p.controlDownHold = p.controlDown;
		p.direction = (bits & Left) != 0 ? -1 : (bits & Right) != 0 || x >= 0 ? 1 : -1;
		p.TryTogglingShield((bits & UseTile) != 0);
	}

	private static void Held(Player p, int bits, int x, int y)
	{
		if (Remote) { Told(p, bits, x); return; }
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
	private static void H(float v) => H(float.IsNaN(v) ? 0x7fc00000 : BitConverter.SingleToInt32Bits(v));
	private static void H(Entity e) { H(e.whoAmI); H(e.position.X); H(e.position.Y); H(e.velocity.X); H(e.velocity.Y); H(e.direction); H(e.width); H(e.height); H(e.wet ? 1 : 0); }
	private static ulong Done() { ulong r = _h; _h = 14695981039346656037UL; return r; }
	private static ulong Of(UnifiedRandom r) { Done(); H((int)Convert.ToInt64(Inext.GetValue(r))); foreach (int s in (int[])Seeds.GetValue(r)) H(s); return Done(); }

	/// `AchievementManager.Save`. The decompiled classes lost the argument of their `JsonObject` attribute (the original has `OptIn`).
	private sealed class OptIn : Newtonsoft.Json.Serialization.DefaultContractResolver
	{
		protected override IList<Newtonsoft.Json.Serialization.JsonProperty> CreateProperties(Type t, Newtonsoft.Json.MemberSerialization m) => base.CreateProperties(t, Newtonsoft.Json.MemberSerialization.OptIn);
	}
	private static void AchievementsFile(string to)
	{
		byte[] key = System.Text.Encoding.ASCII.GetBytes("RELOGIC-TERRARIA");
		using var file = new MemoryStream();
		using var crypto = new System.Security.Cryptography.CryptoStream(file, new System.Security.Cryptography.RijndaelManaged().CreateEncryptor(key, key), System.Security.Cryptography.CryptoStreamMode.Write);
		var bson = new Newtonsoft.Json.Bson.BsonWriter(crypto);
		Newtonsoft.Json.JsonSerializer.Create(new Newtonsoft.Json.JsonSerializerSettings { ContractResolver = new OptIn() }).Serialize(bson, typeof(Achievements.AchievementManager).GetField("_achievements", All).GetValue(Main.Achievements));
		bson.Flush(); crypto.FlushFinalBlock();
		File.WriteAllBytes(to, file.ToArray());
	}

	private sealed class NoSky : Terraria.Graphics.Effects.CustomSky
	{
		public override void Update(GameTime t) { }
		public override void Draw(Microsoft.Xna.Framework.Graphics.SpriteBatch b, float near, float far) { }
		public override bool IsActive() => false;
		public override void Reset() { }
		public override void Activate(Vector2 at, params object[] args) { }
		public override void Deactivate(params object[] args) { }
	}

	private static readonly bool Traced = Environment.GetEnvironmentVariable("STATE_TRACE") is string and not "";

	/// What a click can change, and the random streams.
	private static string Holding()
	{
		Player p = Main.player[0]; Done();
		foreach (Item i in StateClicks.Held(p)) { H(i.type); H(i.stack); H(i.prefix); H(i.favorited ? 1 : 0); H(i.newAndShiny ? 1 : 0); }
		string held = ((uint)Done()).ToString("x");
		foreach (char c in Main.npcChatText ?? "") H(c);
		string said = ((uint)Done()).ToString("x");
		return Hashes() + " held=" + held + " said=" + said;
	}

	private static string Hashes()
	{
		var s = new System.Text.StringBuilder("main=" + ((uint)Of(Main.rand)).ToString("x"));
		foreach (string k in Streams.Keys.Cast<string>().OrderBy(k => k, StringComparer.Ordinal)) s.Append(' ').Append(k.Replace(' ', '_')).Append('=').Append(((uint)Of((UnifiedRandom)Streams[k])).ToString("x"));
		Player p = Main.player[0]; H(p);
		foreach (int v in new[] { p.statLife, p.statMana, p.itemAnimation, p.itemTime, p.selectedItem, p.lifeRegen, p.statDefense, p.immuneTime, p.fallStart, p.mount.Type, (int)MountFrame.GetValue(p.mount), p.inventory[p.selectedItem].type, p.inventory[p.selectedItem].stack, p.dead ? 1 : 0, p.breath, p.jump }) H(v);
		H(p.itemRotation); H(p.itemLocation.X); H(p.itemLocation.Y); H(p.wingTime); H(p.gravity); H(p.maxRunSpeed); H(p.runAcceleration); for (int k = 0; k < p.buffType.Length; k++) { H(p.buffType[k]); H(p.buffTime[k]); }
		s.Append(" players=" + ((uint)Done()).ToString("x"));
		foreach (NPC n in Main.npc) if (n.active) { H(n); H(n.type); H(n.life); H(n.target); foreach (float a in n.ai) H(a); foreach (float a in n.localAI) H(a); H(n.frame.Y); H(n.rotation); H((float)n.frameCounter); }
		s.Append(" npcs=" + ((uint)Done()).ToString("x"));
		foreach (Projectile r in Main.projectile) if (r.active) { H(r); H(r.type); H(r.timeLeft); H(r.damage); H(r.knockBack); foreach (float a in r.ai) H(a); foreach (float a in r.localAI) H(a); H(r.rotation); H(r.frame); }
		s.Append(" projectiles=" + ((uint)Done()).ToString("x"));
		foreach (int v in new[] { Main.playerInventory ? 1 : 0, p.chest, p.sign, p.talkNPC, Main.npcShop, Main.editSign ? 1 : 0, Main.editChest ? 1 : 0, Main.mapFullscreen ? 1 : 0, Main.mouseItem.type, Main.mouseItem.stack }) H(v);
		s.Append(" screen=" + ((uint)Done()).ToString("x"));
		foreach (WorldItem i in Main.item) if (i.active) { H(i); H(i.inner.type); H(i.inner.stack); H(i.inner.prefix); }
		s.Append(" items=" + ((uint)Done()).ToString("x"));
		foreach (LeashedEntity e in (System.Collections.IEnumerable)typeof(LeashedEntity).GetField("ByWhoAmI", All).GetValue(null))
			if (e != null) { H(e.whoAmI); H(e.position.X); H(e.position.Y); H(e.velocity.X); H(e.velocity.Y); if (e is Terraria.GameContent.LeashedEntities.LeashedKite k) { H(k.rotation); H(k.spriteDirection); H(k.windCurrent); H(k.oldRot == null ? 0f : k.oldRot[0]); } }
		return s.Append(" leashed=" + ((uint)Done()).ToString("x")).ToString();
	}
}
