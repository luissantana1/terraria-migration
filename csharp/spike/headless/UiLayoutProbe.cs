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
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using ReLogic.Content;
using ReLogic.Graphics;
using Terraria.GameContent;
using Terraria.UI.Chat;
using Terraria.GameContent.UI.Elements;
using Terraria.Graphics.Renderers;
using Terraria.GameInput;
using Terraria.Initializers;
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
			string widgets = Environment.GetEnvironmentVariable("UI_WIDGET_SPEC");
			string texts = Environment.GetEnvironmentVariable("UI_TEXT_SPEC");
			if (widgets != null || texts != null || Environment.GetEnvironmentVariable("UI_TEXT_DRAW_SPEC") != null) { using (var game2 = new DrawProbeGame()) game2.Run(); }
			else if (script != null) Events(Environment.GetEnvironmentVariable("UI_LAYOUT_SPEC"), script);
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

	// ---- widgets (plan 70, 8b3a) ----
	// UI_WIDGET_SPEC=<ui_widget_fixtures.tsv>. A fixture is "fixture<TAB><name>", then element rows (the layout spec's columns:
	// index, parent, el|state, class name, k=v fields) and step rows "step<TAB>mouseX<TAB>mouseY<TAB>left<TAB>right<TAB>scroll".
	// Fields: ARGS=a,b,... (constructor arguments), SET=key=value;... (public fields and properties), CALL=name:args|name:args
	// (public methods, arguments split by ','), ITEMS=count/height (a UIList: items added), SCROLL=index (a UIList's scrollbar), REMOVE=index (a UIList's Remove of that row's
	// element), CLEAR=1 (a UIList's Clear). A UIList's child rows are added with Add, other rows with Append,
	// L T W H MINW MAXW MINH MAXH PAD MAR HA VA (layout, applied only when present). Values: 1/0 for bool, r/g/b/a for Color,
	// x/y/w/h for Rectangle, x/y for Point and Vector2, null for a nullable.
	// Output: "[ui-widget] tex <asset> <w> <h>" per texture argument; per fixture, after a warm-up update (200 ms), per step: the
	// mouse and buttons set, UserInterface.Update (vanilla), then the root drawn through one SpriteBatch (the batch hooks as the
	// rewriter places them), and the layout of every element in tree order: "[ui-widget] layout <fixture> <step> <i> <class> d:.. i:.. o:..".
	// The draw record gets a mark "<fixture>/<step>" before each frame's draws (DRAW_RECORD). Probe only: no window.
	private sealed class WidgetFixture
	{
		public string Name;
		public List<Spec> Specs = new List<Spec>();
		public List<int[]> Steps = new List<int[]>();
	}

	private static List<WidgetFixture> ReadWidgetFixtures(string path)
	{
		var list = new List<WidgetFixture>();
		WidgetFixture cur = null;
		foreach (string raw in File.ReadAllLines(path))
		{
			if (raw.Length == 0 || raw[0] == '#') continue;
			string[] f = raw.Split('\t');
			if (f[0] == "fixture") { cur = new WidgetFixture { Name = f[1] }; list.Add(cur); continue; }
			if (f[0] == "step")
			{
				cur.Steps.Add(new int[] { int.Parse(f[1], CultureInfo.InvariantCulture), int.Parse(f[2], CultureInfo.InvariantCulture), int.Parse(f[3], CultureInfo.InvariantCulture), int.Parse(f[4], CultureInfo.InvariantCulture), int.Parse(f[5], CultureInfo.InvariantCulture) });
				continue;
			}
			var s = new Spec { Index = int.Parse(f[0], CultureInfo.InvariantCulture), Parent = f[1] == "-" ? -1 : int.Parse(f[1], CultureInfo.InvariantCulture), State = f[2] == "state", Name = f[3] };
			for (int i = 4; i < f.Length; i++)
			{
				int eq = f[i].IndexOf('=');
				s.Fields[f[i].Substring(0, eq)] = f[i].Substring(eq + 1);
			}
			cur.Specs.Add(s);
		}
		return list;
	}

	private static string[] Args(Spec s) => s.Fields.TryGetValue("ARGS", out string v) && v.Length > 0 ? v.Split(',') : new string[0];

	private static int I(string v) => int.Parse(v, CultureInfo.InvariantCulture);

	private static int[] Ints(string v) => Array.ConvertAll(v.Split('/'), x => I(x));

	private static float[] Floats(string v) => Array.ConvertAll(v.Split('/'), x => F(x));

	private static Asset<Texture2D> Req(string path) => global::Terraria.Main.Assets.Request<Texture2D>(path, (AssetRequestMode)1);

	// The probe-side value of a slider: the getter returns it, the setter writes it (the caller's state of vanilla's sliders).
	private sealed class SliderStore
	{
		public float Value;
		public SliderStore(float v) { Value = v; }
		public float Get() => Value;
		public void Set(float v) { Value = v; }
		public void Gamepad() { }
	}

	private static string TextArg(string s) => s == "empty" ? "" : s;

	private static SliderStore Store(string arg) => new SliderStore(F(arg.Substring(arg.IndexOf(':') + 1)));

	// A "+"-separated list of texture paths (UICyclingImage's list).
	private static List<Asset<Texture2D>> ReqList(string v)
	{
		var list = new List<Asset<Texture2D>>();
		foreach (string p in v.Split('+')) list.Add(Req(p));
		return list;
	}

	private static object WidgetValue(string v, Type t)
	{
		Type u = Nullable.GetUnderlyingType(t) ?? t;
		if (v == "null") return null;
		if (u == typeof(string)) return v;
		if (u == typeof(bool)) return v == "1" || v == "true";
		if (u == typeof(int)) return I(v);
		if (u == typeof(float)) return F(v);
		if (u == typeof(Color)) { int[] c = Ints(v); return new Color(c[0], c[1], c[2], c[3]); }
		if (u == typeof(Rectangle)) { int[] r = Ints(v); return new Rectangle(r[0], r[1], r[2], r[3]); }
		if (u == typeof(Point)) { int[] p = Ints(v); return new Point(p[0], p[1]); }
		if (u == typeof(Vector2)) { float[] q = Floats(v); return new Vector2(q[0], q[1]); }
		if (u == typeof(Asset<Texture2D>)) return Req(v);
		throw new NotSupportedException("widget value type " + u.Name);
	}

	// The UI textures of the base widgets (the constructors' requests in GameContent/UI/Elements, plan 70, 8b3a).
	private static readonly string[] WidgetAssetPaths =
	{
		"Images/UI/CharCreation/CategoryPanel", "Images/UI/CharCreation/CategoryPanelBorder", "Images/UI/CharCreation/CategoryPanelHighlight",
		"Images/UI/CharCreation/PanelGrayscale", "Images/UI/CharCreation/SmallPanel", "Images/UI/CharCreation/SmallPanelBorder",
		"Images/UI/PanelBackground", "Images/UI/PanelBorder", "Images/UI/Scrollbar", "Images/UI/Scrollbar2", "Images/UI/ScrollbarInner",
		// 8b3b: the separators' constructors and the slider textures (TextureAssets.ColorBar, ColorBlip, ColorHighlight, ColorSlider).
		"Images/UI/CharCreation/Separator1", "Images/UI/CharCreation/Separator2", "Images/UI/OnePixel",
		"Images/ColorBar", "Images/ColorBlip", "Images/UI/Slider_Highlight", "Images/ColorSlider",
	};

	private static UIElement NewWidget(Spec s)
	{
		string[] a = Args(s);
		switch (s.Name)
		{
			case "UIElement": return new UIElement();
			case "UIPanel": return a.Length == 0 ? new UIPanel() : new UIPanel(Req(a[0]), Req(a[1]), I(a[2]), I(a[3]));
			case "UIImage": return new UIImage(Req(a[0]));
			case "UIImageFramed": return new UIImageFramed(Req(a[0]), (Rectangle)WidgetValue(a[1], typeof(Rectangle)));
			case "UIImageWithBorder": return new UIImageWithBorder(Req(a[0]), Req(a[1]));
			case "UISlicedImage": return new UISlicedImage(Req(a[0]));
			case "UIImageButton": return a.Length > 1 ? new UIImageButton(Req(a[0]), (Rectangle)WidgetValue(a[1], typeof(Rectangle))) : new UIImageButton(Req(a[0]));
			case "UIColoredImageButton": return new UIColoredImageButton(Req(a[0]), a.Length > 1 && a[1] == "1");
			case "UIToggleImage": return new UIToggleImage(Req(a[0]), I(a[1]), I(a[2]), (Point)WidgetValue(a[3], typeof(Point)), (Point)WidgetValue(a[4], typeof(Point)));
			case "UIProgressBar": return new UIProgressBar();
			case "UIList": return new UIList();
			case "UIScrollbar": return a.Length > 0 && a[0] == "cyan" ? new UIScrollbar(UIScrollbar.ColorTheme.Cyan) : new UIScrollbar();
			// plan 70, 8b3b slice 1: the separators, the cycling image (its textures are "+"-separated) and the particle layer.
			case "UIHorizontalSeparator": return a.Length == 0 ? new UIHorizontalSeparator() : new UIHorizontalSeparator(I(a[0]), a[1] == "1");
			case "UIVerticalSeparator": return new UIVerticalSeparator();
			case "UICyclingImage": return new UICyclingImage(ReqList(a[0]));
			case "UIParticleLayer": return new UIParticleLayer();
			// plan 70, 8b3b slice 2: the sliders. ARGS: store:<value> (a probe-side value the getter reads and the setter writes),
			// then the blip ("null" = vanilla's default, "ramp" = a probe function) and the colour (r/g/b/a).
			case "UIVerticalSlider": { var st = Store(a[0]); return new UIVerticalSlider(new Func<float>(st.Get), new Action<float>(st.Set), new Action(st.Gamepad), (Color)WidgetValue(a[1], typeof(Color))); }
			case "UIColoredSlider": { var st = Store(a[0]); Func<float, Color> blip = a[1] == "ramp" ? (Func<float, Color>)(s => new Color((int)(s * 255f), (int)((1f - s) * 255f), 128, 255)) : null; return new UIColoredSlider(null, new Func<float>(st.Get), new Action<float>(st.Set), new Action(st.Gamepad), blip, (Color)WidgetValue(a[2], typeof(Color))); }
			case "UIColoredSliderSimple": return new UIColoredSliderSimple();
			// plan 70, 8b3b slice 3: ARGS=text,scale,large; "empty" is the empty string (a comma cannot be in a fixture argument).
			case "UITextPanel": return new UITextPanel<string>(TextArg(a[0]), F(a[1]), (bool)WidgetValue(a[2], typeof(bool)));
			case "UITextBox": return new UITextBox(TextArg(a[0]), F(a[1]), (bool)WidgetValue(a[2], typeof(bool)));
			// plan 70, 8b4 slice 5: ARGS=text,scale,large for the text widgets; UIHeader ARGS=text; UIIconTextButton
			// ARGS=title,textColor(r/g/b/a),icon (a path or "null"),textSize,alignX,widthReduction (the title is a LocalizedText made of
			// the title as its value: the Language module is 8b5, so the port's caller gives the resolved value).
			case "UIText": return new UIText(TextArg(a[0]), F(a[1]), (bool)WidgetValue(a[2], typeof(bool)));
			case "UISelectableTextPanel": return new UISelectableTextPanel<string>(TextArg(a[0]), F(a[1]), (bool)WidgetValue(a[2], typeof(bool)));
			case "UIHeader": return a.Length == 0 ? new UIHeader() : new UIHeader(TextArg(a[0]));
			case "UIIconTextButton": return new UIIconTextButton(new global::Terraria.Localization.LocalizedText("Probe." + a[0], TextArg(a[0])), (Color)WidgetValue(a[1], typeof(Color)), a[2] == "null" ? null : a[2], F(a[3]), F(a[4]), F(a[5]));
		}
		throw new NotSupportedException("widget class " + s.Name);
	}

	private static void ApplyWidgetLayout(UIElement e, Spec s)
	{
		if (s.Fields.TryGetValue("L", out string l)) e.Left = StyleOf(l);
		if (s.Fields.TryGetValue("T", out string t)) e.Top = StyleOf(t);
		if (s.Fields.TryGetValue("W", out string w)) e.Width = StyleOf(w);
		if (s.Fields.TryGetValue("H", out string h)) e.Height = StyleOf(h);
		if (s.Fields.TryGetValue("MINW", out string minw)) e.MinWidth = StyleOf(minw);
		if (s.Fields.TryGetValue("MAXW", out string maxw)) e.MaxWidth = StyleOf(maxw);
		if (s.Fields.TryGetValue("MINH", out string minh)) e.MinHeight = StyleOf(minh);
		if (s.Fields.TryGetValue("MAXH", out string maxh)) e.MaxHeight = StyleOf(maxh);
		if (s.Fields.TryGetValue("HA", out string ha)) e.HAlign = F(ha);
		if (s.Fields.TryGetValue("VA", out string va)) e.VAlign = F(va);
		if (s.Fields.TryGetValue("PAD", out string pad)) { float[] p = Floats(pad); e.PaddingLeft = p[0]; e.PaddingTop = p[1]; e.PaddingRight = p[2]; e.PaddingBottom = p[3]; }
		if (s.Fields.TryGetValue("MAR", out string mar)) { float[] m = Floats(mar); e.MarginLeft = m[0]; e.MarginTop = m[1]; e.MarginRight = m[2]; e.MarginBottom = m[3]; }
	}

	// "pixels/percent" as a StyleDimension (the layout check's format).
	private static StyleDimension StyleOf(string v)
	{
		string[] p = v.Split('/');
		return new StyleDimension(F(p[0]), F(p[1]));
	}

	private static void ApplyWidgetMembers(object target, Spec s)
	{
		if (s.Fields.TryGetValue("SET", out string set) && set.Length > 0)
		{
			foreach (string kv in set.Split(';'))
			{
				int eq = kv.IndexOf('=');
				string key = kv.Substring(0, eq), value = kv.Substring(eq + 1);
				Type t = target.GetType();
				// 8b4 slice 5: UISelectableTextPanel.IsSelected is a delegate; "Selected=1" sets one that returns the value.
				if (key == "Selected" && target is UISelectableTextPanel<string> sel) { bool sv = value == "1"; sel.IsSelected = _ => sv; continue; }
				FieldInfo fi = t.GetField(key);
				if (fi != null) { fi.SetValue(target, WidgetValue(value, fi.FieldType)); continue; }
				PropertyInfo pi = t.GetProperty(key);
				if (pi == null) throw new MissingMemberException(t.Name, key);
				pi.SetValue(target, WidgetValue(value, pi.PropertyType));
			}
		}
		if (s.Fields.TryGetValue("CALL", out string calls) && calls.Length > 0)
		{
			foreach (string c in calls.Split('|'))
			{
				int colon = c.IndexOf(':');
				string name = c.Substring(0, colon);
				string rest = c.Substring(colon + 1);
				string[] args = rest.Length == 0 ? new string[0] : rest.Split(',');
				Type t = target.GetType();
				MethodInfo mi = null;
				foreach (MethodInfo m in t.GetMethods()) if (m.Name == name && m.GetParameters().Length == args.Length) { mi = m; break; }
				if (mi == null) throw new MissingMethodException(t.Name, name);
				ParameterInfo[] ps = mi.GetParameters();
				object[] vals = new object[args.Length];
				for (int i = 0; i < args.Length; i++) vals[i] = WidgetValue(args[i], ps[i].ParameterType);
				mi.Invoke(target, vals);
			}
		}
	}

	private static void WalkTree(UIElement e, List<UIElement> outList)
	{
		outList.Add(e);
		foreach (UIElement c in e.Children) WalkTree(c, outList);
	}

	// Runs in DrawProbeGame.Draw (the game has been initialized by Game.Run: Main.Assets, Main.spriteBatch and the device exist).
	internal static void Widgets(string specPath)
	{
		var fixtures = ReadWidgetFixtures(specPath);
		{
			// Fonts and the list's scrollbar textures need the asset tables loaded (vanilla's AssetInitializer.LoadFonts).
			try { typeof(AssetInitializer).GetMethod("LoadFonts", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (AssetRequestMode)1 }); }
			catch (TargetInvocationException tie) { var e = tie.InnerException ?? tie; Console.WriteLine("[ui-widget] LoadFonts stopped: " + e.GetType().Name + " " + e.Message.Split('\n')[0]); }
			// Every texture argument is requested once (named for the recorder) and its size printed, for the port's texture table.
			// Every UI texture the 8b3a widgets load (their constructors' requests, listed by the widget sources), and the texture
			// arguments of the fixtures. The magic pixel is vanilla's TextureAssets.MagicPixel (LoadTextures), set here.
			// The local player (vanilla's Main.player[myPlayer]): PlayerInput.IgnoreMouseInterface reads it. A default player is not
			// using an item, so the value is false; the port takes the value as an input (plan 70, 8b3b slice 2).
			if (global::Terraria.Main.player[global::Terraria.Main.myPlayer] == null) global::Terraria.Main.player[global::Terraria.Main.myPlayer] = new global::Terraria.Player();
			Console.WriteLine("[ui-widget] input using-gamepad " + (PlayerInput.UsingGamepad ? 1 : 0) + " ignore-mouse " + (PlayerInput.IgnoreMouseInterface ? 1 : 0));
			var seen = new HashSet<string>();
			var fixed_ = new List<string>(WidgetAssetPaths);
			foreach (var fx in fixtures)
				foreach (var s in fx.Specs)
					foreach (string a in Args(s))
						foreach (string part in a.Split('+'))
							if (part.StartsWith("Images/")) fixed_.Add(part);
			foreach (string a in fixed_)
				if (seen.Add(a))
				{
					var asset = Req(a);
					DrawRecorder.Name(asset.Value, a);
					Console.WriteLine("[ui-widget] tex " + a + " " + asset.Value.Width + " " + asset.Value.Height);
				}
			global::Terraria.GameContent.TextureAssets.MagicPixel = global::Terraria.Main.Assets.Request<Texture2D>("Images\\MagicPixel", (AssetRequestMode)1);
			DrawRecorder.Name(global::Terraria.GameContent.TextureAssets.MagicPixel.Value, "Images/MagicPixel");
			// 8b4: the glyph tag's texture (AssetInitializer: TextGlyph[0] = Images/UI/Glyphs_0), the tag handlers (ChatInitializer.Load) and
			// the client values the text draw reads, pinned: Main.GlobalTimeWrappedHourly (glyph 25's frame) and Main.mouseTextColor (the
			// pulse). Both are client clocks the user has to decide; the port takes them as inputs (plan 70, 8b4 status).
			global::Terraria.GameContent.TextureAssets.TextGlyph[0] = Req("Images/UI/Glyphs_0");
			DrawRecorder.Name(global::Terraria.GameContent.TextureAssets.TextGlyph[0].Value, "Images/UI/Glyphs_0");
			Console.WriteLine("[ui-widget] tex Images/UI/Glyphs_0 " + global::Terraria.GameContent.TextureAssets.TextGlyph[0].Value.Width + " " + global::Terraria.GameContent.TextureAssets.TextGlyph[0].Value.Height);
			try { global::Terraria.Initializers.ChatInitializer.Load(); }
			catch (Exception e) { Console.WriteLine("[ui-widget] ChatInitializer stopped: " + e.GetType().Name + " " + e.Message.Split('\n')[0]); }
			try { global::Terraria.Localization.LanguageManager.Instance.SetLanguage(global::Terraria.Localization.GameCulture.FromName("en-US")); }
			catch (Exception e) { Console.WriteLine("[ui-widget] SetLanguage stopped: " + e.GetType().Name + " " + e.Message.Split('\n')[0]); }
			global::Terraria.Main.GlobalTimeWrappedHourly = 0.1f;
			global::Terraria.Main.mouseTextColor = 0;
			Console.WriteLine("[ui-widget] pins glyph-time " + global::Terraria.Main.GlobalTimeWrappedHourly + " pulse " + global::Terraria.Main.mouseTextColor + " culture " + (global::Terraria.Localization.Language.ActiveCulture == null ? "unset" : global::Terraria.Localization.Language.ActiveCulture.CultureInfo.Name));
			// The slider textures (8b3b): AssetInitializer's LoadTextures assigns them; the probe requests the same files.
			global::Terraria.GameContent.TextureAssets.ColorBar = Req("Images/ColorBar");
			global::Terraria.GameContent.TextureAssets.ColorBlip = Req("Images/ColorBlip");
			global::Terraria.GameContent.TextureAssets.ColorHighlight = Req("Images/UI/Slider_Highlight");
			global::Terraria.GameContent.TextureAssets.ColorSlider = Req("Images/ColorSlider");
			DrawRecorder.Name(global::Terraria.GameContent.TextureAssets.ColorBar.Value, "Images/ColorBar");
			DrawRecorder.Name(global::Terraria.GameContent.TextureAssets.ColorBlip.Value, "Images/ColorBlip");
			DrawRecorder.Name(global::Terraria.GameContent.TextureAssets.ColorHighlight.Value, "Images/UI/Slider_Highlight");
			DrawRecorder.Name(global::Terraria.GameContent.TextureAssets.ColorSlider.Value, "Images/ColorSlider");
			// The sampler the overflow walk uses (plan 70, 8b3a): FNA's MaxAnisotropy of SamplerState.AnisotropicClamp.
			Console.WriteLine("[ui-widget] sampler AnisotropicClamp max-anisotropy " + global::Microsoft.Xna.Framework.Graphics.SamplerState.AnisotropicClamp.MaxAnisotropy + " filter " + global::Microsoft.Xna.Framework.Graphics.SamplerState.AnisotropicClamp.Filter);
			Console.WriteLine("[ui-widget] tex Images/MagicPixel " + global::Terraria.GameContent.TextureAssets.MagicPixel.Value.Width + " " + global::Terraria.GameContent.TextureAssets.MagicPixel.Value.Height);
			foreach (var fx in fixtures)
			{
				// The sliders' statics (UISliderBase.CurrentLockedSlider and CurrentAimedSlider) start clear for each fixture (the port's tree is new).
				UISliderBase.EscapeElements();
				global::Terraria.Main.screenWidth = 1152;
				global::Terraria.Main.screenHeight = 864;
				PlayerInput.CacheOriginalScreenDimensions();
				global::Terraria.Main.UIScale = 1f;
				global::Terraria.Main.gameMenu = true;
				var built = new List<UIElement>();
				foreach (Spec s in fx.Specs)
				{
					UIElement el = s.State ? (UIElement)new UIState() : NewWidget(s);
					ApplyWidgetLayout(el, s);
					ApplyWidgetMembers(el, s);
					built.Add(el);
					if (s.Parent >= 0)
					{
						// A UIList takes its items with Add (its own _items list), other elements with Append.
						if (built[s.Parent] is UIList pl) pl.Add(el);
						else built[s.Parent].Append(el);
					}
				}
				UIElement root = built[0];
				for (int i = 0; i < fx.Specs.Count; i++)
				{
					Spec s = fx.Specs[i];
					if (s.Fields.TryGetValue("ITEMS", out string items))
					{
						string[] ch = items.Split('/');
						var list = (UIList)built[i];
						for (int k = 0; k < I(ch[0]); k++)
						{
							var it = new UIElement();
							it.Width.Set(0f, 1f);
							it.Height.Set(F(ch[1]), 0f);
							list.Add(it);
						}
					}
					// PARTICLES=n: the layer gets n probe particles (ProbeParticle, below), added as UIParticleLayer.AddParticle does.
					if (s.Fields.TryGetValue("PARTICLES", out string pc))
					{
						var layer = (UIParticleLayer)built[i];
						for (int k = 0; k < I(pc); k++) layer.AddParticle(new ProbeParticle(k));
					}
					if (s.Fields.TryGetValue("SCROLL", out string sc)) ((UIList)built[i]).SetScrollbar((UIScrollbar)built[I(sc)]);
					// REMOVE=index removes the element of that row from this list; CLEAR=1 clears it (UIList.Remove and Clear).
					if (s.Fields.TryGetValue("REMOVE", out string rm)) ((UIList)built[i]).Remove(built[I(rm)]);
					if (s.Fields.TryGetValue("CLEAR", out string cl) && cl == "1") ((UIList)built[i]).Clear();
				}
				var ui = new UserInterface();
				ui.SetState((UIState)root);
				ui.Update(new GameTime(TimeSpan.FromMilliseconds(200), TimeSpan.FromMilliseconds(200)));
				for (int st = 0; st < fx.Steps.Count; st++)
				{
					int[] step = fx.Steps[st];
					global::Terraria.Main.mouseX = step[0];
					global::Terraria.Main.mouseY = step[1];
					global::Terraria.Main.mouseLeft = step[2] == 1;
					global::Terraria.Main.mouseRight = step[3] == 1;
					// PlayerInput.Triggers.Current.MouseLeft is the input layer's trigger; the probe sets it from the step (as the mouse button).
					PlayerInput.Triggers.Current.MouseLeft = step[2] == 1;
					PlayerInput.ScrollWheelDeltaForUI = step[4];
					ui.Update(new GameTime(TimeSpan.FromMilliseconds(1000 + 16 * st), TimeSpan.FromMilliseconds(16)));
					string label = fx.Name + "/" + st;
					DrawWidgetFrame(root, label);
					var all = new List<UIElement>();
					WalkTree(root, all);
					for (int i = 0; i < all.Count; i++)
					{
						UIElement e = all[i];
						Console.WriteLine("[ui-widget] layout " + label + " " + i + " " + e.GetType().Name + " d:" + Rect(e.GetDimensions()) + " i:" + Rect(e.GetInnerDimensions()) + " o:" + Rect(e.GetOuterDimensions()));
					}
				}
				Console.WriteLine("[ui-widget] fixture " + fx.Name + " steps " + fx.Steps.Count);
			}
		}
	}

	// A probe-only particle (plan 70, 8b3b): no random draws and no clock. It moves by a fixed step each update, lives 30 + 5 * id
	// updates, and draws one texel of the magic pixel at the anchor plus its offset (through the recorder's Draw shim).
	public sealed class ProbeParticle : IParticle
	{
		private readonly int _id;
		private int _age;
		private Vector2 _offset;

		public ProbeParticle(int id)
		{
			_id = id;
			_offset = new Vector2(id * 7f, id * 3f);
		}

		public bool ShouldBeRemovedFromRenderer => _age >= 30 + 5 * _id;

		public void Update(ref ParticleRendererSettings settings)
		{
			_age++;
			_offset += new Vector2(1.5f, -0.5f);
		}

		public void Draw(ref ParticleRendererSettings settings, SpriteBatch spriteBatch)
		{
			Vector2 p = settings.AnchorPosition + _offset;
			DrawRecorder.Draw(spriteBatch, global::Terraria.GameContent.TextureAssets.MagicPixel.Value, p, new Rectangle(0, 0, 1, 1), new Color(255, 255 - 3 * _age, 128 + _id, 255));
		}
	}

	// ---- text (plan 70, 8b4) ----
	// UI_TEXT_SPEC=<ui_text_fixtures.tsv> (the dispatch in DrawRecordProbe.cs). Runs in DrawProbeGame.Draw after the fonts are
	// loaded (vanilla's AssetInitializer.LoadFonts). Lines (prefix "[ui-text] "):
	//   culture <name>                                 Language.ActiveCulture (Utils.WordwrapString's rule)
	//   font <label> <lineSpacing> <spacing bits> <default char code>
	//   measure <label> <id> <w bits> <h bits>         DynamicSpriteFont.MeasureString of the raw text (DrawBorderString's measure)
	//   run <label> <id> <scale bits> <origin x bits>,<origin y bits>      then one "glyph" line per glyph drawn:
	//   glyph <k> <tex w>x<tex h> <rect x,y,w,h> <x bits> <y bits>
	// Glyphs: ReLogic's DrawCustomFast on (position - origin * scale), which is a line-for-line twin of InternalDrawFast's loop
	// (ReLogic.dll, decompiled into terraria-reference/decompiled-pristine); the SpriteBatch calls cannot be hooked per glyph
	// without rewriting ReLogic. The text row of each DrawString call is recorded by DrawRecorder (the draw record).
	private static readonly string[] TextFontLabels = { "ItemStack", "MouseText", "DeathText", "CombatText0", "CombatText1" };

	private static Asset<DynamicSpriteFont> TextFont(string label)
	{
		switch (label)
		{
			case "ItemStack": return FontAssets.ItemStack;
			case "MouseText": return FontAssets.MouseText;
			case "DeathText": return FontAssets.DeathText;
			case "CombatText0": return FontAssets.CombatText[0];
			case "CombatText1": return FontAssets.CombatText[1];
		}
		throw new ArgumentException(label);
	}

	private static string TextArg(string raw, bool escapes)
	{
		if (raw == "empty") return "";
		if (!escapes) return raw;
		return raw.Replace("\\n", "\n").Replace("\\r", "\r").Replace("\\t", "\t");
	}

	internal static void Texts(string specPath)
	{
		try { typeof(AssetInitializer).GetMethod("LoadFonts", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (AssetRequestMode)1 }); }
		catch (TargetInvocationException tie) { var e = tie.InnerException ?? tie; Console.WriteLine("[ui-text] LoadFonts stopped: " + e.GetType().Name + " " + e.Message.Split('\n')[0]); }
		// Language.ActiveCulture is the localisation's (LanguageManager, loaded from the embedded JSON). The probe sets English, as
		// the game does at start, so Utils.WordwrapString has its culture; a failure is printed, and the wordwrap lines are then skipped.
		bool cultureSet = false;
		try
		{
			global::Terraria.Localization.LanguageManager.Instance.SetLanguage(global::Terraria.Localization.GameCulture.FromName("en-US"));
			cultureSet = global::Terraria.Localization.Language.ActiveCulture != null;
		}
		catch (Exception e) { Console.WriteLine("[ui-text] SetLanguage stopped: " + e.GetType().Name + " " + e.Message.Split('\n')[0]); }
		Console.WriteLine("[ui-text] culture " + (cultureSet ? global::Terraria.Localization.Language.ActiveCulture.CultureInfo.Name : "unset"));
		Console.WriteLine("[ui-text] lcid zh-Hans " + new CultureInfo("zh-Hans").LCID + " zh-Hant " + new CultureInfo("zh-Hant").LCID);
		var strings = new List<string[]>();
		var scales = new List<float>();
		var anchors = new List<float[]>();
		var cultureNames = new List<string>();
		var widths = new List<float>();
		var firsts = new List<float>();
		var tagStrings = new List<string[]>();
		var lwidths = new List<float>();
		foreach (string raw in File.ReadAllLines(specPath))
		{
			if (raw.Length == 0 || raw[0] == '#') continue;
			string[] f = raw.Split('\t');
			switch (f[0])
			{
				case "string": strings.Add(new string[] { f[1], TextArg(f[2], true) }); break;
				case "scale": scales.Add(F(f[1])); break;
				case "origin": { string[] p = f[1].Split(','); anchors.Add(new float[] { F(p[0]), F(p[1]) }); break; }
				case "culture": cultureNames.Add(f[1]); break;
				case "width": widths.Add(F(f[1])); break;
				case "first": firsts.Add(F(f[1])); break;
				case "tag": tagStrings.Add(new string[] { f[1], TextArg(f[2], false) }); break;
				case "lwidth": lwidths.Add(F(f[1])); break;
			}
		}
		foreach (string label in TextFontLabels)
		{
			DynamicSpriteFont font = TextFont(label).Value;
			Console.WriteLine("[ui-text] font " + label + " " + font.LineSpacing + " " + Bits(font.CharacterSpacing) + " " + (int)font.DefaultCharacter);
		}
		foreach (string[] s in strings)
		{
			foreach (string label in TextFontLabels)
			{
				DynamicSpriteFont font = TextFont(label).Value;
				Vector2 m = font.MeasureString(s[1]);
				Console.WriteLine("[ui-text] measure " + label + " " + s[0] + " " + Bits(m.X) + " " + Bits(m.Y));
				foreach (float sc in scales)
				{
					foreach (float[] an in anchors)
					{
						Vector2 scale = new Vector2(sc, sc);
						Vector2 origin = new Vector2(an[0], an[1]) * m;
						Vector2 pos = new Vector2(13.375f, 27.5f);
						Vector2 start = pos - origin * scale;
						Console.WriteLine("[ui-text] run " + label + " " + s[0] + " " + Bits(sc) + " " + Bits(origin.X) + "," + Bits(origin.Y));
						int k = 0;
						font.DrawCustomFast((Texture2D tex, Vector2 p, Rectangle rect, Vector2 sx) =>
						{
							Console.WriteLine("[ui-text] glyph " + k + " " + tex.Width + "x" + tex.Height + " " + rect.X + "," + rect.Y + "," + rect.Width + "," + rect.Height + " " + Bits(p.X) + " " + Bits(p.Y));
							k++;
						}, s[1], start, scale);
					}
				}
			}
		}
		// Slice 2 (word wrap): ReLogic's CreateWrappedText for each culture, width and first-line offset; the scaled overload that
		// LayoutSnippets uses; and Utils.WordwrapString (the Language's culture) with 10 lines.
		var enUS = new CultureInfo("en-US");
		foreach (string[] s in strings)
		{
			foreach (string label in TextFontLabels)
			{
				DynamicSpriteFont font = TextFont(label).Value;
				foreach (string cn in cultureNames)
				{
					var ci = new CultureInfo(cn);
					foreach (float w in widths)
						foreach (float first in firsts)
							Console.WriteLine("[ui-text] wrap " + label + " " + s[0] + " " + cn + " " + ci.LCID + " " + Bits(w) + " " + Bits(first) + " " + Esc(font.CreateWrappedText(s[1], w, first, ci)));
				}
				foreach (float sc in scales)
					foreach (float w in widths)
						foreach (float first in firsts)
							Console.WriteLine("[ui-text] wrapscaled " + label + " " + s[0] + " " + Bits(sc) + " " + Bits(w) + " " + Bits(first) + " " + Esc(font.CreateWrappedText(s[1], sc, w, first, enUS)));
				if (!cultureSet) continue;
				foreach (float w in widths)
				{
					int lineAmount;
					string[] arr = global::Terraria.Utils.WordwrapString(s[1], font, (int)w, 10, out lineAmount);
					Console.WriteLine("[ui-text] wordwrap " + label + " " + s[0] + " " + (int)w + " " + lineAmount);
					for (int k = 0; k < arr.Length; k++)
						Console.WriteLine("[ui-text] wline " + label + " " + s[0] + " " + (int)w + " " + k + " " + (arr[k] == null ? "null" : Esc(arr[k])));
				}
			}
		}
		// Slice 3 (tags and snippets): ChatManager.ParseMessage (font-free), then the snippets' layout (LayoutSnippets and
		// GetStringSize) on each label. The pulse is Main.mouseTextColor (0 at the start, as the client's own copy).
		// The tag handlers are registered by vanilla's ChatInitializer.Load (Main.Initialize calls it; the probe does not run Initialize).
		try { global::Terraria.Initializers.ChatInitializer.Load(); }
		catch (Exception e) { Console.WriteLine("[ui-text] ChatInitializer stopped: " + e.GetType().Name + " " + e.Message.Split('\n')[0]); }
		Console.WriteLine("[ui-text] pulse " + global::Terraria.Main.mouseTextColor);
		foreach (string[] t in tagStrings)
		{
			List<TextSnippet> sn;
			try { sn = ChatManager.ParseMessage(t[1], Color.White); }
			catch (Exception e) { Console.WriteLine("[ui-text] parse " + t[0] + " FAIL " + e.GetType().Name); continue; }
			Console.WriteLine("[ui-text] parse " + t[0] + " " + sn.Count);
			// The visible colour at pulses (Main.mouseTextColor is the client pulse, an input here; reset to 0 after).
			foreach (int pulse in new[] { 0, 1, 128, 255 })
			{
				global::Terraria.Main.mouseTextColor = (byte)pulse;
				for (int k = 0; k < sn.Count; k++)
				{
					Console.WriteLine("[ui-text] wave " + t[0] + " " + k + " " + pulse + " " + Rgba(sn[k].GetVisibleColor()));
				}
			}
			global::Terraria.Main.mouseTextColor = 0;
			for (int k = 0; k < sn.Count; k++)
			{
				TextSnippet x = sn[k];
				Console.WriteLine("[ui-text] snip " + t[0] + " " + k + " " + x.GetType().Name + " " + Esc(x.Text) + " " + Rgba(x.Color) + " " + (x.CheckForHover ? 1 : 0) + " " + (x.DeleteWhole ? 1 : 0) + " " + (x.UseRawColor ? 1 : 0) + " " + (x.TextOriginal == null ? "null" : Esc(x.TextOriginal)) + " " + Rgba(x.GetVisibleColor()));
			}
		}
		foreach (string[] t in tagStrings)
		{
			foreach (string label in TextFontLabels)
			{
				DynamicSpriteFont font = TextFont(label).Value;
				foreach (float sc in scales)
				{
					foreach (float lw in lwidths)
					{
						List<PositionedSnippet> ps;
						try { ps = ChatManager.LayoutSnippets(font, ChatManager.ParseMessage(t[1], Color.White), new Vector2(sc, sc), lw).ToList(); }
						catch (Exception e) { Console.WriteLine("[ui-text] layout " + label + " " + t[0] + " FAIL " + e.GetType().Name); continue; }
						Vector2 size = ChatManager.GetStringSize(ps);
						Console.WriteLine("[ui-text] layout " + label + " " + t[0] + " " + Bits(sc) + " " + Bits(lw) + " " + ps.Count + " " + Bits(size.X) + " " + Bits(size.Y));
						for (int k = 0; k < ps.Count; k++)
						{
							PositionedSnippet p = ps[k];
							Console.WriteLine("[ui-text] lpos " + label + " " + t[0] + " " + Bits(sc) + " " + Bits(lw) + " " + k + " " + p.OrigIndex + " " + p.Line + " " + Bits(p.Position.X) + " " + Bits(p.Position.Y) + " " + Bits(p.Size.X) + " " + Bits(p.Size.Y) + " " + p.Snippet.GetType().Name + " " + Esc(p.Snippet.Text));
						}
					}
				}
			}
		}
	}

	// ---- text draws (plan 70, 8b4 slice 4) ----
	// UI_TEXT_DRAW_SPEC=<ui_text_draw_fixtures.tsv>. One row per call of vanilla's text draw API (ChatManager's draw half, Utils.DrawBorderString
	// and friends), each in its own SpriteBatch.Begin/End (state `ui`: alpha, LinearClamp, UIScaleMatrix; `pt`: alpha, PointClamp, identity),
	// drawn at (40.25, 30.5). The calls reach the record through the rewritten host (DrawRecorder.Text, with DRAW_RECORD_GLYPHS=1 the glyph
	// rows too, and DrawBatchProbe for the begins). Row: draw<TAB>id<TAB>func<TAB>font<TAB>text<TAB>key=value... Funcs: border, borderm,
	// big, fourway, cws, ccs, ccshadow, snip, snipshadow, snipws, snipwsc. Keys: scale, anchor (ax/ay), width, color (r/g/b/a), border
	// (fourway's border colour), state, spread, ignore, mouse (x/y), pulse (Main.mouseTextColor), gtime (Main.GlobalTimeWrappedHourly).
	// Lines "[ui-text-draw] ret <id> ..." print the return value (a Vector2 as bits) or the hovered snippet index.
	// Fonts as the text probe's labels. The client values the draw reads (pulse, glyph time, mouse) are pinned per row.
	internal static void TextDraws(string specPath)
	{
		try { typeof(AssetInitializer).GetMethod("LoadFonts", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (AssetRequestMode)1 }); }
		catch (TargetInvocationException tie) { var e = tie.InnerException ?? tie; Console.WriteLine("[ui-text-draw] LoadFonts stopped: " + e.GetType().Name + " " + e.Message.Split('\n')[0]); }
		try { global::Terraria.Localization.LanguageManager.Instance.SetLanguage(global::Terraria.Localization.GameCulture.FromName("en-US")); }
		catch (Exception e) { Console.WriteLine("[ui-text-draw] SetLanguage stopped: " + e.GetType().Name + " " + e.Message.Split('\n')[0]); }
		Console.WriteLine("[ui-text-draw] culture " + (global::Terraria.Localization.Language.ActiveCulture == null ? "unset" : global::Terraria.Localization.Language.ActiveCulture.CultureInfo.Name));
		try { global::Terraria.Initializers.ChatInitializer.Load(); }
		catch (Exception e) { Console.WriteLine("[ui-text-draw] ChatInitializer stopped: " + e.GetType().Name + " " + e.Message.Split('\n')[0]); }
		global::Terraria.GameContent.TextureAssets.TextGlyph[0] = Req("Images/UI/Glyphs_0");
		DrawRecorder.Name(global::Terraria.GameContent.TextureAssets.TextGlyph[0].Value, "Images/UI/Glyphs_0");
		Console.WriteLine("[ui-text-draw] tex Images/UI/Glyphs_0 " + global::Terraria.GameContent.TextureAssets.TextGlyph[0].Value.Width + " " + global::Terraria.GameContent.TextureAssets.TextGlyph[0].Value.Height);
		var sb = global::Terraria.Main.spriteBatch;
		global::Terraria.Main.screenWidth = 1152;
		global::Terraria.Main.screenHeight = 864;
		PlayerInput.CacheOriginalScreenDimensions();
		global::Terraria.Main.UIScale = 1f;
		foreach (string raw in File.ReadAllLines(specPath))
		{
			if (raw.Length == 0 || raw[0] == '#') continue;
			string[] f = raw.Split('\t');
			if (f[0] != "draw") continue;
			string id = f[1], func = f[2];
			DynamicSpriteFont font = TextFont(f[3]).Value;
			string text = TextArg(f[4], true);
			var kv = new Dictionary<string, string>();
			for (int i = 5; i < f.Length; i++) { int eq = f[i].IndexOf('='); kv[f[i].Substring(0, eq)] = f[i].Substring(eq + 1); }
			float scale = kv.ContainsKey("scale") ? F(kv["scale"]) : 1f;
			float[] anchor = kv.ContainsKey("anchor") ? Floats(kv["anchor"]) : new float[] { 0f, 0f };
			float width = kv.ContainsKey("width") ? F(kv["width"]) : -1f;
			int[] cc = kv.ContainsKey("color") ? Ints(kv["color"]) : new int[] { 255, 255, 255, 255 };
			int[] bc = kv.ContainsKey("border") ? Ints(kv["border"]) : new int[] { 0, 0, 0, 255 };
			Color color = new Color(cc[0], cc[1], cc[2], cc[3]);
			Color border = new Color(bc[0], bc[1], bc[2], bc[3]);
			float spread = kv.ContainsKey("spread") ? F(kv["spread"]) : 2f;
			bool ignore = kv.ContainsKey("ignore") && kv["ignore"] == "1";
			float[] mouse = kv.ContainsKey("mouse") ? Floats(kv["mouse"]) : new float[] { -1f, -1f };
			global::Terraria.Main.mouseTextColor = (byte)(kv.ContainsKey("pulse") ? I(kv["pulse"]) : 0);
			global::Terraria.Main.GlobalTimeWrappedHourly = kv.ContainsKey("gtime") ? F(kv["gtime"]) : 0.1f;
			global::Terraria.Main.mouseX = (int)mouse[0];
			global::Terraria.Main.mouseY = (int)mouse[1];
			bool pt = kv.ContainsKey("state") && kv["state"] == "pt";
			Vector2 pos = new Vector2(40.25f, 30.5f);
			DrawRecorder.Mark(id);
			DrawBatchProbe.Mark(id);
			DrawRecorder.SetBlend(BlendState.AlphaBlend);
			SamplerState sampler = pt ? SamplerState.PointClamp : SamplerState.LinearClamp;
			Matrix matrix = pt ? Matrix.Identity : global::Terraria.Main.UIScaleMatrix;
			DrawBatchProbe.Begin(BlendState.AlphaBlend, sampler, null, matrix);
			sb.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, sampler, DepthStencilState.None, null, null, matrix);
			string ret = "";
			Vector2 sc2 = new Vector2(scale, scale);
			Vector2 origin = new Vector2(anchor[0], anchor[1]) * font.MeasureString(text);
			int hovered = -1;
			try
			{
				switch (func)
				{
					case "border": global::Terraria.Utils.DrawBorderString(sb, text, pos, color, scale, anchor[0], anchor[1]); break;
					case "borderm": { Vector2 r = global::Terraria.Utils.DrawBorderStringMeasured(sb, text, pos, color, scale, anchor[0], anchor[1]); ret = Bits(r.X) + "," + Bits(r.Y); break; }
					case "big": { Vector2 r = global::Terraria.Utils.DrawBorderStringBig(sb, text, pos, color, scale, anchor[0], anchor[1]); ret = Bits(r.X) + "," + Bits(r.Y); break; }
					case "fourway": global::Terraria.Utils.DrawBorderStringFourWay(sb, font, text, pos.X, pos.Y, color, border, origin, scale); break;
					case "cws": global::Terraria.UI.Chat.ChatManager.DrawColorCodedStringWithShadow(sb, font, text, pos, color, 0f, origin, sc2, width, spread); break;
					case "ccs": { Vector2 r = global::Terraria.UI.Chat.ChatManager.DrawColorCodedString(sb, font, text, pos, color, 0f, origin, sc2, width, ignore); ret = Bits(r.X) + "," + Bits(r.Y); break; }
					case "ccshadow": global::Terraria.UI.Chat.ChatManager.DrawColorCodedStringShadow(sb, font, text, pos, color, 0f, origin, sc2, width, spread); break;
					case "snip": global::Terraria.UI.Chat.ChatManager.DrawColorCodedString(sb, font, ChatManager.ParseMessage(text, Color.White), pos, color, 0f, origin, sc2, out hovered, width, ignore); ret = "hover " + hovered; break;
					case "snipshadow":
						{
							var laid = ChatManager.LayoutSnippets(font, ChatManager.ParseMessage(text, Color.White), sc2, width).ToList();
							global::Terraria.UI.Chat.ChatManager.DrawColorCodedStringShadow(sb, font, laid, pos, color, 0f, origin, sc2, spread);
							break;
						}
					case "snipws": global::Terraria.UI.Chat.ChatManager.DrawColorCodedStringWithShadow(sb, font, ChatManager.ParseMessage(text, Color.White).ToArray(), pos, 0f, origin, sc2, out hovered, width, spread); ret = "hover " + hovered; break;
					case "snipwsc": global::Terraria.UI.Chat.ChatManager.DrawColorCodedStringWithShadow(sb, font, ChatManager.ParseMessage(text, Color.White).ToArray(), pos, color, 0f, origin, sc2, out hovered, width, spread); ret = "hover " + hovered; break;
					default: throw new ArgumentException(func);
				}
			}
			catch (Exception e) { ret = "FAIL " + e.GetType().Name; }
			DrawRecorder.SetBlend(null);
			DrawBatchProbe.End();
			sb.End();
			Console.WriteLine("[ui-text-draw] ret " + id + " " + ret);
		}
		global::Terraria.Main.mouseTextColor = 0;
		Console.WriteLine("[ui-text-draw] done");
	}

	// The probe's escape for one text in a line: backslash, newline, carriage return and tab (the port writes the same).
	private static string Rgba(Color c) => c.R.ToString("x2", CultureInfo.InvariantCulture) + c.G.ToString("x2", CultureInfo.InvariantCulture) + c.B.ToString("x2", CultureInfo.InvariantCulture) + c.A.ToString("x2", CultureInfo.InvariantCulture);

	private static string Esc(string t) => t.Replace("\\", "\\\\").Replace("\n", "\\n").Replace("\r", "\\r").Replace("\t", "\\t");

	private static void DrawWidgetFrame(UIElement root, string label)
	{
		var sb = global::Terraria.Main.spriteBatch;
		DrawRecorder.Mark(label);
		DrawBatchProbe.Mark(label);
		DrawRecorder.SetBlend(BlendState.AlphaBlend);
		DrawBatchProbe.Begin(BlendState.AlphaBlend, SamplerState.LinearClamp, null, global::Terraria.Main.UIScaleMatrix);
		sb.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, SamplerState.LinearClamp, DepthStencilState.None, null, null, global::Terraria.Main.UIScaleMatrix);
		root.Draw(sb);
		DrawRecorder.SetBlend(null);
		DrawBatchProbe.End();
		sb.End();
	}
}
