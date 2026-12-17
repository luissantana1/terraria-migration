// plan 71, T3 (sub-step 9c1b): the vanilla UI link probe. It runs vanilla's own UILinkPointNavigator (static, as in
// vanilla) over the three-page fixture below and a scripted list of directions and hotbar keys, one Update per row,
// and prints one line per tick after the update. The Rust replay (rust/crates/trs_input/src/link_replay.rs) reads the
// same script and prints the same lines; compare them line by line (the Rust lines have no prefix).
//
// Script (UI_LINK_SCRIPT=<ui_link_script.tsv>): see the header of link_replay.rs. Rows: "<tick> <dir> <hotbar>" with dir in
// none|left|right|up|down and hotbar in none|minus|plus; "header invisible=0|1" gives PlayerInput.InvisibleGamepadInMenus
// (the probe prints a WARN line when the live value differs). Lines starting with '#' are comments.
//
// Per tick, the probe resets the triggers (TriggersPack.Current.Reset, which keeps UsedMovementKey), sets the keys of the
// row, then calls UILinkPointNavigator.Update(). The game menu is open (Terraria.Main.gameMenu = true), so the keyboard mode and
// the building and Available checks are skipped, as the Rust side assumes. The line:
//   [ui-link] tick=<n> cur=<CurrentPage> old=<OldPage> point=<CurrentPoint> inuse=<0|1> override=<OverridePoint>
//   xcd=<XCooldown> ycd=<YCooldown> plcd=<PageLeftCD> prcd=<PageRightCD> mouse=<PlayerInput.MouseX>,<PlayerInput.MouseY>
// The private cooldown statics are read by reflection (they are not public in vanilla).
//
// Fixture (BuildThreePages): page 1000 with points 1, 2, 3 at (100,100), (200,100), (300,100), PageOnRight 1001; page
// 1001 with points 10 and 11 at (400,300) and (500,300), PageOnLeft 1000; page 1002 with point 20 at (0,0), PageOnLeft 1001.
// Ends: 1 and 10 have left -3 (EndLeft), 3 and 11 have right -4 (EndRight), 20 has left -3 and right -4; every point's
// up is -1 (EndUp) and down is -2 (EndDown). RegisterPage(page, id, true) in the order 1000, 1001, 1002.
//
// Probe only: the game object is constructed so that vanilla's statics exist (the layout probe's pattern); it is not run
// (no window), and it is not built or run by plan 71's sub-step (the build script is written, not run).
//
// Line prefix: "[ui-link] ".
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.GameInput;
using Terraria.UI.Gamepad;

namespace Terraria.PortDiag;

public static class UiLinkProbeProgram
{
	[STAThread]
	private static void Main()
	{
		string save = Path.Combine(Environment.CurrentDirectory, "save");
		Directory.CreateDirectory(save);
		Program.SavePath = save;
		AppDomain.CurrentDomain.AssemblyResolve += (object sender, ResolveEventArgs sargs) =>
		{
			string resourceName = new AssemblyName(sargs.Name).Name + ".dll";
			string text = Array.Find(typeof(Program).Assembly.GetManifestResourceNames(), (string element) => element.EndsWith(resourceName));
			if (text == null) return null;
			using Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(text);
			byte[] array = new byte[stream.Length];
			stream.Read(array, 0, array.Length);
			return Assembly.Load(array);
		};
		string path = Environment.GetEnvironmentVariable("UI_LINK_SCRIPT");
		if (string.IsNullOrEmpty(path)) throw new InvalidOperationException("UI_LINK_SCRIPT is not set");
		RunProbe(path);
	}

	// Separate method: the JIT loads Main (with its ReLogic fields) and DrawProbeGame when it compiles a method that uses them,
	// so this must run after the resolver in Main is set (as DrawRecordProbe's RunGame does).
	[System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
	private static void RunProbe(string path)
	{
		using (var game = new DrawProbeGame())
		{
			RunLinks(path);
		}
	}

	private sealed class Row
	{
		public int Tick;
		public string Dir;
		public string Hotbar;
	}

	private static void RunLinks(string path)
	{
		bool invisible = false;
		var rows = new List<Row>();
		foreach (string raw in File.ReadAllLines(path))
		{
			string line = raw.Trim();
			if (line.Length == 0 || line.StartsWith("#", StringComparison.Ordinal)) continue;
			string[] f = line.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
			if (f[0] == "header")
			{
				invisible = f[1] == "invisible=1";
				continue;
			}
			rows.Add(new Row { Tick = int.Parse(f[0], CultureInfo.InvariantCulture), Dir = f[1], Hotbar = f[2] });
		}

		// Vanilla's own state for an open game menu (Terraria.Main.gameMenu skips the building and Available checks in Update).
		Terraria.Main.UIScale = 1f;
		Terraria.Main.gameMenu = true;
		Terraria.Main.myPlayer = 0;
		Terraria.Main.player[0] = new Player();
		PlayerInput.Triggers.Initialize();
		PlayerInput.MouseX = 0;
		PlayerInput.MouseY = 0;
		PlayerInput.NavigatorRebindingLock = 0;

		BuildThreePages();

		if (PlayerInput.InvisibleGamepadInMenus != invisible)
		{
			Console.WriteLine("[ui-link] WARN InvisibleGamepadInMenus is " + (PlayerInput.InvisibleGamepadInMenus ? 1 : 0) + ", the script says " + (invisible ? 1 : 0));
		}

		foreach (Row row in rows)
		{
			TriggersSet cur = PlayerInput.Triggers.Current;
			cur.Reset();
			cur.Left = row.Dir == "left";
			cur.Right = row.Dir == "right";
			cur.Up = row.Dir == "up";
			cur.Down = row.Dir == "down";
			cur.HotbarMinus = row.Hotbar == "minus";
			cur.HotbarPlus = row.Hotbar == "plus";

			UILinkPointNavigator.Update();

			Console.WriteLine("[ui-link] tick=" + row.Tick
				+ " cur=" + UILinkPointNavigator.CurrentPage
				+ " old=" + UILinkPointNavigator.OldPage
				+ " point=" + UILinkPointNavigator.CurrentPoint
				+ " inuse=" + (UILinkPointNavigator.InUse ? 1 : 0)
				+ " override=" + UILinkPointNavigator.OverridePoint
				+ " xcd=" + StaticInt("XCooldown")
				+ " ycd=" + StaticInt("YCooldown")
				+ " plcd=" + StaticInt("PageLeftCD")
				+ " prcd=" + StaticInt("PageRightCD")
				+ " mouse=" + PlayerInput.MouseX + "," + PlayerInput.MouseY);
		}
	}

	private static int StaticInt(string name)
	{
		FieldInfo field = typeof(UILinkPointNavigator).GetField(name, BindingFlags.NonPublic | BindingFlags.Static);
		if (field == null) throw new MissingFieldException(name);
		return (int)field.GetValue(null);
	}

	private static void BuildThreePages()
	{
		var p1000 = new UILinkPage();
		p1000.PageOnRight = 1001;
		p1000.LinkMap.Add(1, new UILinkPoint(1, true, -3, 2, -1, -2));
		p1000.LinkMap.Add(2, new UILinkPoint(2, true, 1, 3, -1, -2));
		p1000.LinkMap.Add(3, new UILinkPoint(3, true, 2, -4, -1, -2));
		p1000.LinkMap[1].Position = new Vector2(100f, 100f);
		p1000.LinkMap[2].Position = new Vector2(200f, 100f);
		p1000.LinkMap[3].Position = new Vector2(300f, 100f);
		UILinkPointNavigator.RegisterPage(p1000, 1000, true);

		var p1001 = new UILinkPage();
		p1001.PageOnLeft = 1000;
		p1001.LinkMap.Add(10, new UILinkPoint(10, true, -3, 11, -1, -2));
		p1001.LinkMap.Add(11, new UILinkPoint(11, true, 10, -4, -1, -2));
		p1001.LinkMap[10].Position = new Vector2(400f, 300f);
		p1001.LinkMap[11].Position = new Vector2(500f, 300f);
		UILinkPointNavigator.RegisterPage(p1001, 1001, true);

		var p1002 = new UILinkPage();
		p1002.PageOnLeft = 1001;
		p1002.LinkMap.Add(20, new UILinkPoint(20, true, -3, -4, -1, -2));
		UILinkPointNavigator.RegisterPage(p1002, 1002, true);
	}
}
