// plan 70, 8b2 slices 2 and 3: the vanilla UI core probe. Two modes, chosen by the environment:
//
// Layout (UI_LAYOUT_SPEC=<ui_layout_fixtures.tsv>): builds the three fixture trees with vanilla's own UIState and UIElement
// (StyleDimension, Alignment, padding, margin and Append are vanilla's), sets the screen size and the UI scale through vanilla's
// own paths (PlayerInput.CacheOriginalScreenDimensions and the Main.UIScale setter), calls Recalculate on the root for each
// frame, and prints the dimensions, the inner and the outer rectangle of every element as float bit patterns (8 hex digits each).
//   frame <fixture> <scale bits> <screen width> <screen height>
//   <fixture> <index> <name> d:<x> <y> <w> <h> i:<x> <y> <w> <h> o:<x> <y> <w> <h>
//   d = GetDimensions (after the margin), i = GetInnerDimensions (after the padding), o = GetOuterDimensions (before the margin).
//
// Events (UI_EVENT_SCRIPT=<ui_event_script.tsv>, with UI_LAYOUT_SPEC for the menu fixture): the menu fixture at 1152x864, a
// UserInterface (vanilla's), and every element listening to every mouse event. Each scripted step sets the mouse, the buttons and
// the scroll wheel, then the action, then calls UserInterface.Update (vanilla's). Printed:
//   prim topoint <x>,<y> -> <px>,<py> | prim contains <rect> <px>,<py> -> <true|false>     (the primitives the port relies on)
//   layers <count>, then "layer <index> <name> <scale type>" for the live list (Main.SetupDrawInterfaceLayers, vanilla's)
//   step <n>, then "<kind> <listening index> <target index> <x> <y>" (+ " <scroll value>" for ScrollWheel) in the order the handlers ran
// Probe only: the game object is constructed so that vanilla's statics exist; it is not run (no window).
//
// Line prefix: "[ui-layout] " for the layout mode, "[ui-events] " for the event mode.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Runtime.CompilerServices;
using Microsoft.Xna.Framework;
using Terraria.GameInput;
using Terraria.UI;

namespace Terraria.PortDiag;

public static class UiLayoutProbeProgram
{
	[STAThread]
	private static void Main()
	{
		string save = Path.Combine(Environment.CurrentDirectory, "save");
		Directory.CreateDirectory(save);
		Program.SavePath = save;
		// The embedded libraries load from the exe's manifest resources, as in DrawProbeProgram.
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
		RunLayout();
	}

	[MethodImpl(MethodImplOptions.NoInlining)]
	private static void RunLayout()
	{
		// Constructing the game creates vanilla's Main instance (the UIScale setter reads Main.instance.UIScaleMax); it is not run.
		using (var game = new DrawProbeGame())
		{
			string script = Environment.GetEnvironmentVariable("UI_EVENT_SCRIPT");
			if (script != null) Events(Environment.GetEnvironmentVariable("UI_LAYOUT_SPEC"), script);
			else Layout(Environment.GetEnvironmentVariable("UI_LAYOUT_SPEC"));
		}
	}

	private sealed class Spec
	{
		public int Index;
		public int Parent;
		public bool State;
		public string Name;
		public Dictionary<string, string> Fields = new Dictionary<string, string>();
	}

	private static string Bits(float f) => BitConverter.SingleToInt32Bits(f).ToString("x8", CultureInfo.InvariantCulture);

	private static string Rect(CalculatedStyle c) => Bits(c.X) + " " + Bits(c.Y) + " " + Bits(c.Width) + " " + Bits(c.Height);

	private static float F(string s) => float.Parse(s, CultureInfo.InvariantCulture);

	// "<pixels>/<percent>" as a StyleDimension; the default when the key is absent.
	private static StyleDimension Dim(Spec s, string key, string fallback)
	{
		string v = s.Fields.TryGetValue(key, out string x) ? x : fallback;
		string[] p = v.Split('/');
		return new StyleDimension(F(p[0]), F(p[1]));
	}

	private static float[] Four(Spec s, string key)
	{
		string v = s.Fields.TryGetValue(key, out string x) ? x : "0/0/0/0";
		string[] p = v.Split('/');
		var r = new float[4];
		for (int i = 0; i < 4; i++) r[i] = F(p[i]);
		return r;
	}

	private static float Scalar(Spec s, string key) => s.Fields.TryGetValue(key, out string x) ? F(x) : 0f;

	// The fixtures of the spec file, in file order. Each fixture's specs are in index order.
	private static List<KeyValuePair<string, List<Spec>>> ReadFixtures(string specPath)
	{
		var fixtures = new List<KeyValuePair<string, List<Spec>>>();
		List<Spec> current = null;
		foreach (string raw in File.ReadAllLines(specPath))
		{
			if (raw.Length == 0 || raw[0] == '#') continue;
			string[] f = raw.Split('\t');
			if (f[0] == "fixture")
			{
				current = new List<Spec>();
				fixtures.Add(new KeyValuePair<string, List<Spec>>(f[1], current));
				continue;
			}
			var s = new Spec { Index = int.Parse(f[1], CultureInfo.InvariantCulture), Parent = f[2] == "-" ? -1 : int.Parse(f[2], CultureInfo.InvariantCulture), State = f[3] == "state", Name = f[4] };
			for (int i = 5; i < f.Length; i++)
			{
				int eq = f[i].IndexOf('=');
				s.Fields[f[i].Substring(0, eq)] = f[i].Substring(eq + 1);
			}
			current.Add(s);
		}
		return fixtures;
	}

	// Builds one fixture with vanilla's classes: element i is built[i] (the spec's index order).
	private static List<UIElement> Build(List<Spec> specs)
	{
		var built = new List<UIElement>();
		foreach (Spec s in specs)
		{
			if (s.State)
			{
				// vanilla's UIState constructor: Width and Height 100%, then Recalculate.
				built.Add(new UIState());
				continue;
			}
			var el = new UIElement();
			built.Add(el);
			el.Left = Dim(s, "L", "0/0");
			el.Top = Dim(s, "T", "0/0");
			el.Width = Dim(s, "W", "0/0");
			el.Height = Dim(s, "H", "0/0");
			el.MinWidth = Dim(s, "MINW", "0/0");
			el.MaxWidth = Dim(s, "MAXW", "0/1");
			el.MinHeight = Dim(s, "MINH", "0/0");
			el.MaxHeight = Dim(s, "MAXH", "0/1");
			el.HAlign = Scalar(s, "HA");
			el.VAlign = Scalar(s, "VA");
			float[] pad = Four(s, "PAD");
			el.PaddingLeft = pad[0]; el.PaddingTop = pad[1]; el.PaddingRight = pad[2]; el.PaddingBottom = pad[3];
			float[] mar = Four(s, "MAR");
			el.MarginLeft = mar[0]; el.MarginTop = mar[1]; el.MarginRight = mar[2]; el.MarginBottom = mar[3];
			built[s.Parent].Append(el);
		}
		return built;
	}

	private static void Layout(string specPath)
	{
		// Scale and screen of each frame. The scales are below UIScaleMax at their screen, so the setter does not clamp them.
		var frames = new (float Scale, int W, int H)[] { (1.0f, 1152, 864), (1.2f, 1152, 864), (0.75f, 1920, 1080), (1.5f, 1920, 1080) };
		foreach (var fx in ReadFixtures(specPath))
		{
			// vanilla's UIState constructor runs at the screen the frame sets, so the first frame's screen is set before the build.
			global::Terraria.Main.screenWidth = frames[0].W;
			global::Terraria.Main.screenHeight = frames[0].H;
			PlayerInput.CacheOriginalScreenDimensions();
			global::Terraria.Main.UIScale = frames[0].Scale;
			List<UIElement> built = Build(fx.Value);
			UIElement root = built[0];
			foreach (var fr in frames)
			{
				global::Terraria.Main.screenWidth = fr.W;
				global::Terraria.Main.screenHeight = fr.H;
				PlayerInput.CacheOriginalScreenDimensions();
				global::Terraria.Main.UIScale = fr.Scale;
				root.Recalculate();
				Console.WriteLine("[ui-layout] frame " + fx.Key + " " + Bits(global::Terraria.Main.UIScale) + " " + fr.W + " " + fr.H);
				for (int i = 0; i < built.Count; i++)
				{
					UIElement e = built[i];
					Console.WriteLine("[ui-layout] " + fx.Key + " " + i + " " + fx.Value[i].Name + " d:" + Rect(e.GetDimensions())
						+ " i:" + Rect(e.GetInnerDimensions()) + " o:" + Rect(e.GetOuterDimensions()));
				}
			}
		}
		// Informational, not compared: the UI scale setter clamps to UIScaleMax (Main.cs 2640-2657) on a small screen.
		global::Terraria.Main.screenWidth = 800;
		global::Terraria.Main.screenHeight = 600;
		PlayerInput.CacheOriginalScreenDimensions();
		global::Terraria.Main.UIScale = 1.5f;
		Console.WriteLine("[ui-layout] clamp-probe requested 1.5 at 800x600 used " + Bits(global::Terraria.Main.UIScale));
	}

	// ---- events (slice 3) ----

	private static void Events(string specPath, string scriptPath)
	{
		var menu = ReadFixtures(specPath).Find(f => f.Key == "menu").Value;
		global::Terraria.Main.screenWidth = 1152;
		global::Terraria.Main.screenHeight = 864;
		PlayerInput.CacheOriginalScreenDimensions();
		global::Terraria.Main.UIScale = 1f;
		global::Terraria.Main.gameMenu = true; // vanilla's Update skips IgnoreMouseInterface (which needs a player) while the game menu is up

		// The primitives the port relies on: Vector2.ToPoint and Rectangle.Contains.
		foreach (var p in new[] { new Vector2(-0.5f, 2.7f), new Vector2(2.5f, 3.5f), new Vector2(9.99f, 9.99f), new Vector2(10f, 10f), new Vector2(-0.0f, 0.0f), new Vector2(0.4f, 0.6f) })
		{
			Point q = p.ToPoint();
			Console.WriteLine("[ui-events] prim topoint " + p.X.ToString("R", CultureInfo.InvariantCulture) + "," + p.Y.ToString("R", CultureInfo.InvariantCulture) + " -> " + q.X + "," + q.Y);
		}
		var box = new Microsoft.Xna.Framework.Rectangle(0, 0, 10, 10);
		foreach (var q in new[] { new Point(0, 0), new Point(9, 9), new Point(10, 5), new Point(5, 10), new Point(-1, 5) })
			Console.WriteLine("[ui-events] prim contains 0,0,10,10 " + q.X + "," + q.Y + " -> " + box.Contains(q).ToString().ToLowerInvariant());

		// The live layer list (Main.SetupDrawInterfaceLayers builds it once; no drawing).
		var game = global::Terraria.Main.instance;
		typeof(global::Terraria.Main).GetMethod("SetupDrawInterfaceLayers", BindingFlags.NonPublic | BindingFlags.Instance).Invoke(game, null);
		var layers = (List<GameInterfaceLayer>)typeof(global::Terraria.Main).GetField("_gameInterfaceLayers", BindingFlags.NonPublic | BindingFlags.Instance).GetValue(game);
		Console.WriteLine("[ui-events] layers " + layers.Count);
		for (int i = 0; i < layers.Count; i++)
			Console.WriteLine("[ui-events] layer " + i + " " + layers[i].Name + " " + layers[i].ScaleType);

		List<UIElement> built = Build(menu);
		var menuRoot = (UIState)built[0];
		var other = new UIState();
		int step = -1;
		for (int i = 0; i < built.Count; i++)
		{
			int idx = i;
			UIElement e = built[i];
			e.OnLeftMouseDown += (evt, l) => Log("LeftDown", l, evt.Target, evt);
			e.OnLeftMouseUp += (evt, l) => Log("LeftUp", l, evt.Target, evt);
			e.OnLeftClick += (evt, l) => Log("LeftClick", l, evt.Target, evt);
			e.OnLeftDoubleClick += (evt, l) => Log("LeftDoubleClick", l, evt.Target, evt);
			e.OnRightMouseDown += (evt, l) => Log("RightDown", l, evt.Target, evt);
			e.OnRightMouseUp += (evt, l) => Log("RightUp", l, evt.Target, evt);
			e.OnRightClick += (evt, l) => Log("RightClick", l, evt.Target, evt);
			e.OnRightDoubleClick += (evt, l) => Log("RightDoubleClick", l, evt.Target, evt);
			e.OnMouseOver += (evt, l) => Log("MouseOver", l, evt.Target, evt);
			e.OnMouseOut += (evt, l) => Log("MouseOut", l, evt.Target, evt);
			e.OnScrollWheel += (evt, l) => Log("ScrollWheel", l, evt.Target, evt);
		}
		var ui = new UserInterface();
		current = built;
		// SetState starts vanilla's 200 ms click-disable (ResetState). A silent warm-up frame of 200 ms ends it before step 0.
		ui.SetState(menuRoot);
		Quiet = true;
		ui.Update(new GameTime(TimeSpan.FromMilliseconds(200), TimeSpan.FromMilliseconds(200)));
		Quiet = false;
		foreach (string raw in File.ReadAllLines(scriptPath))
		{
			if (raw.Length == 0 || raw[0] == '#' || raw.StartsWith("step\t")) continue;
			string[] c = raw.Split('\t');
			step = int.Parse(c[0], CultureInfo.InvariantCulture);
			global::Terraria.Main.mouseX = int.Parse(c[1], CultureInfo.InvariantCulture);
			global::Terraria.Main.mouseY = int.Parse(c[2], CultureInfo.InvariantCulture);
			global::Terraria.Main.mouseLeft = c[3] == "1";
			global::Terraria.Main.mouseRight = c[4] == "1";
			int elapsed = int.Parse(c[5], CultureInfo.InvariantCulture);
			int total = int.Parse(c[6], CultureInfo.InvariantCulture);
			PlayerInput.ScrollWheelDeltaForUI = int.Parse(c[7], CultureInfo.InvariantCulture);
			Console.WriteLine("[ui-events] step " + step);
			if (c[8] == "set_other") ui.SetState(other);
			else if (c[8] == "set_menu") ui.SetState(menuRoot);
			ui.Update(new GameTime(TimeSpan.FromMilliseconds(total), TimeSpan.FromMilliseconds(elapsed)));
		}
		Console.WriteLine("[ui-events] done steps " + (step + 1));
	}

	private static List<UIElement> current;
	private static bool Quiet;

	private static void Log(string kind, UIElement listening, UIElement target, UIMouseEvent evt)
	{
		if (Quiet) return;
		int l = current.IndexOf(listening), t = current.IndexOf(target);
		string extra = evt is UIScrollWheelEvent sw ? " " + sw.ScrollWheelValue : "";
		Console.WriteLine("[ui-events] " + kind + " " + l + " " + t + " " + evt.MousePosition.X.ToString("R", CultureInfo.InvariantCulture) + " " + evt.MousePosition.Y.ToString("R", CultureInfo.InvariantCulture) + extra);
	}
}
