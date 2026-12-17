// plan 71, probe pass E3 (2026-12-17): the vanilla producer dumps of the UI link points at three UI scales.
//
// Each case runs one vanilla draw that calls UILinkPointNavigator.SetPosition (the producer), with the Main and Player inputs
// set to the values the Rust test of the same producer uses, at UI scales 1.0, 1.5 and 2.0. The probe-side recorder: the
// points of the draw are cleared before it (Points[id].Position = 0) and read back after it, so the dump is what the draw
// stored (SetPosition stores Position * Terraria.Main.UIScale, UILinkPointNavigator.cs 477-479). The UI scale is set through the
// private field `_uiScaleUsed` (the public setter clamps to UIScaleMax, which depends on the window size, and the probe has
// no window size to rely on); the effective value is printed.
//
// The texture sizes are the real assets: each case prints the size of its texture (Images/Extra_259 and the others), so the
// Rust fixtures can be checked against them.
//
// Output lines (prefix "[lp] "):
//   [lp] tex <name> <w>x<h>
//   [lp] scale=<s> ui=<effective> max=<UIScaleMax>
//   [lp] scale=<s> id=<point> pos=<x>,<y>
// The Rust dump (trs_ui, `write_linkpoint_dump`, TRS_LINKPOINT_DUMP) prints the same lines from the stored values.
//
// Cases: "loadout" (Main.DrawLoadoutButtons, Main.cs 42829-42886, points 312-314). Entry: LinkPointScaleProbeProgram.Main
// (csc -main), with DrawRecordProbe.cs for DrawProbeGame. Run through tools/build-linkpoint-probe.sh; never run in the
// real saves or the sandbox (the probe's save folder is the working directory's `save`).
using System;
using System.Globalization;
using System.IO;
using System.Reflection;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Terraria.Achievements;
using Terraria.GameContent;
using Terraria.GameInput;
using Terraria.Initializers;
using Terraria.UI.Gamepad;

namespace Terraria.PortDiag;

public static class LinkPointScaleProbeProgram
{
	private static readonly double[] Scales = { 1.0, 1.5, 2.0 };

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
		// The game types are used only in Start: Main above is JIT-compiled before the resolver runs, so a reference to
		// DrawProbeGame (a Terraria.Main) there would fail to load ReLogic (the same split as UiLinkProbe.RunPagesProbe).
		Start();
	}

	[System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
	private static void Start()
	{
		DrawProbeGame.PagesHook = () => Run();
		using (var game = new DrawProbeGame())
		{
			game.Run();
		}
	}

	private static string F(float v)
	{
		return v.ToString("R", CultureInfo.InvariantCulture);
	}

	private static void Run()
	{
		// The setup of UiLinkProbe.RunPages (the navigator needs its pages registered; the fonts and the advisor objects exist).
		Terraria.Main.myPlayer = 0;
		Terraria.Main.player[0] = new Player();
		Terraria.Main.gameMenu = false;
		FieldInfo achievementsField = typeof(Terraria.Main).GetField("_achievements", BindingFlags.Instance | BindingFlags.NonPublic);
		FieldInfo advisorField = typeof(Terraria.Main).GetField("_achievementAdvisor", BindingFlags.Instance | BindingFlags.NonPublic);
		achievementsField.SetValue(Terraria.Main.instance, new AchievementManager());
		advisorField.SetValue(Terraria.Main.instance, new Terraria.UI.AchievementAdvisor());
		AchievementInitializer.Load();
		Terraria.Main.AchievementAdvisor.Initialize();
		typeof(AssetInitializer).GetMethod("LoadFonts", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (ReLogic.Content.AssetRequestMode)1 });
		PlayerInput.Initialize();
		PlayerInput.Triggers.Initialize();
		UILinksInitializer.Load();

		Run_Loadout();
	}

	// The Rust inputs of loadout_buttons.rs `input()`: screen 1152, inventory top 100, both optional rows, inventory scale 0.85,
	// loadout 0, mouse at (0, 0), no mouse interface.
	private static void Run_Loadout()
	{
		Texture2D tex = TextureAssets.Extra[259].Value;
		Console.WriteLine("[lp] tex Images/Extra_259 " + tex.Width + "x" + tex.Height);

		FieldInfo scaleField = typeof(Terraria.Main).GetField("_uiScaleUsed", BindingFlags.Static | BindingFlags.NonPublic);
		MethodInfo draw = typeof(Terraria.Main).GetMethod("DrawLoadoutButtons", BindingFlags.Static | BindingFlags.NonPublic);
		Terraria.Main.screenWidth = 1152;
		Terraria.Main.inventoryScale = 0.85f;
		Terraria.Main.mouseX = 0;
		Terraria.Main.mouseY = 0;
		Terraria.Main.mouseText = false;
		Terraria.Main.mouseLeft = false;
		Terraria.Main.mouseLeftRelease = false;

		foreach (double s in Scales)
		{
			scaleField.SetValue(null, (float)s);
			Console.WriteLine("[lp] scale=" + s.ToString("R", CultureInfo.InvariantCulture) + " ui=" + F(Terraria.Main.UIScale) + " max=" + F(Terraria.Main.instance.UIScaleMax));
			for (int id = 312; id <= 314; id++) UILinkPointNavigator.Points[id].Position = Vector2.Zero;
			Terraria.Main.spriteBatch.Begin();
			try
			{
				draw.Invoke(null, new object[] { 100, true, true });
			}
			finally
			{
				Terraria.Main.spriteBatch.End();
			}
			for (int id = 312; id <= 314; id++)
			{
				Vector2 p = UILinkPointNavigator.Points[id].Position;
				Console.WriteLine("[lp] scale=" + s.ToString("R", CultureInfo.InvariantCulture) + " id=" + id + " pos=" + F(p.X) + "," + F(p.Y));
			}
		}
	}
}
