using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.GameInput;

namespace Terraria.PortDiag;

// Plan 70 (8c1 part 7, sub-slice 1): the smart cursor comparison battery, the vanilla side. SMART_CURSOR_BATTERY=<fixture file>
// SMART_CURSOR_OUT=<out file> runs vanilla `SmartCursorHelper.SmartCursorLookup` on every state of the fixture and logs
// `SmartCursorShowing`, `SmartCursorX/Y`, `Player.tileTargetX/Y`, the locked direction and the continuity coordinates, one line
// per state. The Rust port runs the same fixture (rust/crates/terraria_rs/src/player/smart_cursor.rs, test
// `smart_cursor_battery_equals_vanilla`) and writes the same lines; the two files are compared with cmp.
// Fixture format: csharp/spike/headless/smart_cursor_fixtures.tsv (header comment). Own world (a scratch tile array); nothing
// is read from or written to a save. The process exits after the run.
internal static class SmartCursorBattery
{
	private static readonly FieldInfo LockedDir = typeof(SmartCursorHelper).GetField("_lockedDesiredDirection", BindingFlags.NonPublic | BindingFlags.Static);
	private static readonly FieldInfo LockedCont = typeof(SmartCursorHelper).GetField("_lockedContinuityCoords", BindingFlags.NonPublic | BindingFlags.Static);

	internal static void RunIfRequested()
	{
		string fixture = Environment.GetEnvironmentVariable("SMART_CURSOR_BATTERY");
		if (string.IsNullOrEmpty(fixture)) return;
		string outPath = Environment.GetEnvironmentVariable("SMART_CURSOR_OUT");
		int code = 0;
		try { Run(fixture, outPath); }
		catch (Exception e) { Console.WriteLine("[SMART-CURSOR] battery failed: " + e); code = 1; }
		Environment.Exit(code);
	}

	private static readonly SortedSet<int> Items = new SortedSet<int>();
	private static int peersSet;

	private static int I(string s) => int.Parse(s, CultureInfo.InvariantCulture);

	private static void Run(string fixture, string outPath)
	{
		var sb = new StringBuilder();
		int states = 0;
		Main.netMode = 0;
		Main.myPlayer = 0;
		Main.SmartCursorWanted_Mouse = true;
		Main.screenPosition = Vector2.Zero;
		Main.screenWidth = 1920;
		Main.screenHeight = 1080;
		// The one vanilla table the port's grid needs besides the generated sets: Main.wallHouse (set by loops in Main.cs).
		var wh = new StringBuilder("#wallhouse");
		for (int w = 0; w < Main.wallHouse.Length; w++) if (Main.wallHouse[w]) wh.Append(' ').Append(w);
		sb.Append(wh).Append('\n');
		foreach (string raw in File.ReadAllLines(fixture))
		{
			string line = raw;
			int hash = line.IndexOf('#');
			if (hash >= 0) line = line.Substring(0, hash);
			string[] t = line.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
			if (t.Length == 0) continue;
			switch (t[0])
			{
			case "scene":
				Scene(I(t[1]), I(t[2]), t.Length > 3 ? double.Parse(t[3], CultureInfo.InvariantCulture) : 100.0);
				break;
			case "T": Fill(t, 0); break;
			case "W": Fill(t, 1); break;
			case "L": Fill(t, 2); break;
			case "R": Fill(t, 3); break;
			case "N": Main.tile[I(t[1]), I(t[2])] = null; break;
			case "S":
				sb.Append(State(t)).Append('\n');
				states++;
				break;
			default: throw new Exception("unknown fixture command " + t[0]);
			}
		}
		// The held item fields the port reads, per item type of the fixture (the port's item defaults are checked against them).
		foreach (int ty in Items)
		{
			Item it = new Item();
			it.SetDefaults(ty);
			sb.Append("#item " + ty + " " + it.type + " " + it.createTile + " " + it.createWall + " " + it.tileWand + " " + it.tileBoost + " " + it.pick + " " + it.axe + " " + it.hammer + " " + it.placeStyle + " " + it.paint + " " + it.paintCoating).Append('\n');
		}
		if (!string.IsNullOrEmpty(outPath)) File.WriteAllText(outPath, sb.ToString());
		else Console.Write(sb.ToString());
		Console.WriteLine("[SMART-CURSOR] battery states " + states + " out " + outPath);
	}

	private static void Scene(int w, int h, double surface)
	{
		Main.maxTilesX = w;
		Main.maxTilesY = h;
		Main.worldSurface = surface;
		Main.tile = new Tile[w, h];
		for (int x = 0; x < w; x++)
			for (int y = 0; y < h; y++)
				Main.tile[x, y] = new Tile();
	}

	private static void Fill(string[] t, int kind)
	{
		int x0 = I(t[1]), y0 = I(t[2]), x1 = I(t[3]), y1 = I(t[4]);
		int a = I(t[5]);
		for (int x = x0; x <= x1; x++)
			for (int y = y0; y <= y1; y++)
			{
				Tile tile = Main.tile[x, y];
				switch (kind)
				{
				case 0:
					tile.active(active: true);
					tile.type = (ushort)a;
					tile.frameX = 0;
					tile.frameY = 0;
					for (int k = 6; k < t.Length; k++)
					{
						string f = t[k];
						if (f == "h") tile.halfBrick(halfBrick: true);
						else if (f.Length == 2 && f[0] == 's') tile.slope((byte)(f[1] - '0'));
						else if (f == "i") tile.inActive(inActive: true);
						else if (f == "a") tile.actuator(actuator: true);
						else if (f == "air") tile.active(active: false);
						else if (f.StartsWith("fx=")) tile.frameX = (short)I(f.Substring(3));
						else if (f.StartsWith("fy=")) tile.frameY = (short)I(f.Substring(3));
						else if (f.StartsWith("p=")) tile.color((byte)I(f.Substring(2)));
						else throw new Exception("tile flag " + f);
					}
					break;
				case 1: tile.wall = (ushort)a; break;
				case 2:
					tile.liquid = (byte)a;
					if (t.Length > 6 && t[6] == "l") tile.lava(lava: true);
					else if (t.Length > 6 && t[6] == "h") tile.honey(honey: true);
					break;
				case 3:
					if (a == 1) tile.wire(wire: true);
					else if (a == 2) tile.wire2(wire2: true);
					else if (a == 3) tile.wire3(wire3: true);
					else tile.wire4(wire4: true);
					break;
				}
			}
	}

	private static string Fmt(object nullablePoint)
	{
		if (nullablePoint == null) return "-";
		Point p = (Point)nullablePoint;
		return p.X + "," + p.Y;
	}

	private static string State(string[] t)
	{
		string name = t[1];
		var kv = new Dictionary<string, string>();
		for (int i = 2; i < t.Length; i++)
		{
			int eq = t[i].IndexOf('=');
			kv[t[i].Substring(0, eq)] = t[i].Substring(eq + 1);
		}
		string Get(string k, string d) => kv.TryGetValue(k, out string v) ? v : d;
		int px = I(Get("px", "0")), py = I(Get("py", "0"));
		int dir = I(Get("dir", "1"));
		int grav = I(Get("grav", "1"));
		int item = I(Get("item", "0"));
		int mx = I(Get("mx", "0")), my = I(Get("my", "0"));
		Player p = new Player();
		p.whoAmI = 0;
		p.active = true;
		p.dead = false;
		p.position = new Vector2(px, py);
		p.direction = dir;
		p.gravDir = grav;
		p.width = 20;
		p.height = 42;
		p.controlUseItem = Get("use", "1") == "1";
		p.poundRelease = Get("pound", "0") == "1";
		p.ActuationRodLock = Get("rodlock", "0") == "1";
		p.ActuationRodLockSetting = Get("rodset", "0") == "1";
		p.blockRange = I(Get("blockrange", "0"));
		Items.Add(item);
		p.inventory[0].SetDefaults(item);
		int paint = I(Get("paint", "0"));
		if (paint != 0)
		{
			Items.Add(paint);
			p.inventory[54].SetDefaults(paint);
			p.inventory[54].stack = 1;
		}
		Main.player[0] = p;
		Main.SmartCursorWanted_Mouse = Get("sc", "1") == "1";
		Main.dayTime = Get("day", "1") == "1";
		Main.bloodMoon = Get("blood", "0") == "1";
		Main.moonPhase = I(Get("moon", "0"));
		Main.raining = Get("rain", "0") == "1";
		// Plan 70 8c1 part 13 (section c7): cloud alpha, gamepad readings, netMode and peers, chests. Every value is set per state.
		Main.cloudAlpha = float.Parse(Get("cloud", "0"), CultureInfo.InvariantCulture);
		Main.SmartCursorWanted_GamePad = Get("scpad", "1") == "1";
		PlayerInput.CurrentInputMode = Get("pad", "0") == "1" ? InputMode.XBoxGamepad : InputMode.Mouse;
		PlayerInput.GamepadThumbstickLeft = Get("idle", "1") == "1" ? Vector2.Zero : new Vector2(0.5f, 0f);
		PlayerInput.GamepadThumbstickRight = Vector2.Zero;
		Main.netMode = I(Get("net", "0"));
		for (int k = 1; k <= peersSet; k++) { Main.player[k] = new Player(); Main.player[k].whoAmI = k; }
		peersSet = 0;
		if (kv.TryGetValue("peers", out string peerSpec))
		{
			foreach (string spec in peerSpec.Split(';'))
			{
				string[] a = spec.Split(',');
				peersSet++;
				Player q = new Player();
				q.whoAmI = peersSet;
				q.active = true;
				q.dead = false;
				q.position = new Vector2(I(a[0]), I(a[1]));
				q.width = I(a[2]);
				q.height = I(a[3]);
				q.itemAnimation = I(a[4]);
				q.inventory[0].SetDefaults(I(a[5]));
				Items.Add(I(a[5]));
				Main.player[peersSet] = q;
			}
		}
		if (kv.TryGetValue("chest", out string chestSpec))
		{
			string[] a = chestSpec.Split(',');
			int cx = I(a[0]), cy = I(a[1]);
			int idx = Chest.FindChest(cx, cy);
			if (idx == -1) idx = Chest.CreateChest(cx, cy);
			Chest c = Main.chest[idx];
			for (int i = 0; i < c.item.Length; i++) c.item[i] = new Item();
			if (a[2] == "no") { c.item[0].SetDefaults(1); c.item[0].stack = 1; }
		}
		Main.remixWorld = false;
		Main.hardMode = Get("hard", "0") == "1";
		Main.time = double.Parse(Get("time", "0"), CultureInfo.InvariantCulture);
		Terraria.GameContent.UI.WiresUI.Settings.ToolMode = (Terraria.GameContent.UI.WiresUI.Settings.MultiToolMode)I(Get("wires", "1"));
		Player.SmartCursorSettings.SmartAxeAfterPickaxe = Get("axe", "0") == "1";
		Player.SmartCursorSettings.SmartBlocksEnabled = Get("blocks", "0") == "1";
		Main.mouseX = mx;
		Main.mouseY = grav == -1 ? Main.screenHeight - my : my;
		Vector2 mouse = Main.MouseWorld;
		Player.tileTargetX = (int)(mouse.X / 16f);
		Player.tileTargetY = (int)(mouse.Y / 16f);
		if (kv.TryGetValue("tt", out string tt))
		{
			string[] a = tt.Split(',');
			Player.tileTargetX = I(a[0]);
			Player.tileTargetY = I(a[1]);
		}
		// Grapple projectiles: "grap=cx,cy;cx,cy" (centres in pixels).
		int grapCount = 0;
		if (kv.TryGetValue("grap", out string g))
		{
			foreach (string c in g.Split(';'))
			{
				string[] a = c.Split(',');
				Projectile pr = new Projectile();
				pr.width = 2;
				pr.height = 2;
				pr.position = new Vector2(I(a[0]) - 1, I(a[1]) - 1);
				Main.projectile[100 + grapCount] = pr;
				p.grappling[grapCount] = 100 + grapCount;
				grapCount++;
			}
		}
		p.grapCount = grapCount;
		if (Get("keep", "0") != "1")
		{
			LockedDir.SetValue(null, null);
			LockedCont.SetValue(null, null);
		}
		int repeat = I(Get("repeat", "1"));
		// A repeated state moves the mouse by (rx, ry) pixels between the calls (continuity states).
		int rx = I(Get("rx", "0")), ry = I(Get("ry", "0"));
		var o = new StringBuilder();
		for (int r = 0; r < repeat; r++)
		{
			if (r > 0)
			{
				Main.mouseX += rx;
				Main.mouseY += grav == -1 ? -ry : ry;
				Vector2 m2 = Main.MouseWorld;
				Player.tileTargetX = (int)(m2.X / 16f);
				Player.tileTargetY = (int)(m2.Y / 16f);
			}
			int ttx0 = Player.tileTargetX, tty0 = Player.tileTargetY;
			string err = "";
			Main.SmartCursorX = 0;
			Main.SmartCursorY = 0;
			try { SmartCursorHelper.SmartCursorLookup(p); }
			catch (Exception e) { err = " throws=" + e.GetType().Name; }
			if (r > 0) o.Append(" | ");
			o.Append("show=" + (Main.SmartCursorShowing ? 1 : 0) + " x=" + Main.SmartCursorX + " y=" + Main.SmartCursorY
				+ " tt=" + Player.tileTargetX + "," + Player.tileTargetY + " lock=" + Fmt(LockedDir.GetValue(null)) + " cont=" + Fmt(LockedCont.GetValue(null)) + err);
			_ = ttx0; _ = tty0;
		}
		return name + " " + o;
	}
}
