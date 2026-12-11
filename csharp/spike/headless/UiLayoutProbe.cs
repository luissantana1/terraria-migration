// plan 70, 8b2 slice 2: the vanilla layout probe. It builds the three fixture trees of ui_layout_fixtures.tsv with vanilla's own
// UIState and UIElement (the StyleDimension, Alignment, padding, margin and Append code is vanilla's), sets the screen size and
// the UI scale through vanilla's own paths (PlayerInput.CacheOriginalScreenDimensions and the global::Terraria.Main.UIScale setter), calls
// Recalculate on the root for each frame, and prints the dimensions, the inner and the outer rectangle of every element as the
// float bit patterns (8 hex digits each), so the port can be compared bit for bit.
// Line format (stdout, prefix "[ui-layout] "):
//   frame <fixture> <scale bits> <screen width> <screen height>
//   <fixture> <index> <name> d:<x> <y> <w> <h> i:<x> <y> <w> <h> o:<x> <y> <w> <h>
// d = GetDimensions (after the margin), i = GetInnerDimensions (after the padding), o = GetOuterDimensions (before the margin).
// Env: UI_LAYOUT_SPEC=<path to ui_layout_fixtures.tsv>. The frames (scale, screen) are the list in rust/crates/trs_ui/tests/layout.rs.
// Probe only: the game object is constructed so that vanilla's statics exist; it is not run (no window).
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Runtime.CompilerServices;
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
			Layout(Environment.GetEnvironmentVariable("UI_LAYOUT_SPEC"));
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

	private static void Layout(string specPath)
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

		// Scale and screen of each frame. The scales are below UIScaleMax at their screen, so the setter does not clamp them.
		var frames = new (float Scale, int W, int H)[] { (1.0f, 1152, 864), (1.2f, 1152, 864), (0.75f, 1920, 1080), (1.5f, 1920, 1080) };
		foreach (var fx in fixtures)
		{
			var built = new List<UIElement>();
			UIState root = null;
			foreach (Spec s in fx.Value)
			{
				if (s.State)
				{
					// vanilla's UIState constructor: Width and Height 100%, then Recalculate.
					root = new UIState();
					built.Add(root);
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
}
