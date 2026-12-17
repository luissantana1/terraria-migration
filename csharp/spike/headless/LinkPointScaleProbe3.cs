// plan 71, probe pass E3c (2026-12-17): the vanilla producer dumps of the UI link points (group 2) at three UI scales.
//
// Each case runs one vanilla draw that calls UILinkPointNavigator.SetPosition (the producer), with the Main and Player inputs
// set to the values the Rust test of the same producer uses, at UI scales 1.0, 1.5 and 2.0. Same method as
// LinkPointScaleProbe.cs (pass E3): the probe-side recorder clears the points before the draw and reads them after it, so the
// dump is what the draw stored (SetPosition stores Position * Terraria.Main.UIScale, UILinkPointNavigator.cs 477-479). The UI
// scale is set through the private field `_uiScaleUsed`; the effective value is printed.
//
// The texture sizes are the real assets: each case prints the size of its textures, so the Rust fixtures can be checked.
//
// Output lines (prefix "[lp] "):
//   [lp] tex <name> <w>x<h>
//   [lp] scale=<s> ui=<effective> max=<UIScaleMax>
//   [lp] scale=<s> id=<point> pos=<x>,<y>
// The Rust dumps (trs_ui, TRS_LINKPOINT3_DUMP, one test per producer) print the same lines from the stored values.
//
// Cases: "toggles" (CraftingUI.DrawGridToggle, points 11001; CraftingUI.DrawCraftFromNearbyChestsToggle, point 11003);
// "options" (IngameOptions.Draw, points 2900 + n and 2930 + k, the Shortcuts INGAMEOPTIONS_BUTTONS_LEFT/RIGHT). The options
// hover pass (Main.DrawMouseOver, cs 1462, after every producer) throws headless and is skipped by the probe (noted in the output).
// Entry: LinkPointScaleProbe3Program.Main (csc -main), with DrawRecordProbe.cs for DrawProbeGame. Run through
// tools/build-linkpoint-probe3.sh; never run in the real saves or the sandbox (the probe's save folder is the working
// directory's `save`).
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
using Terraria.Localization;
using Terraria.UI;
using Terraria.UI.Gamepad;

namespace Terraria.PortDiag;

public static class LinkPointScaleProbe3Program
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
		// The game types are used only in Start (the same split as LinkPointScaleProbe.cs).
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

	private static string S(double v)
	{
		return v.ToString("R", CultureInfo.InvariantCulture);
	}

	private static void Run()
	{
		// The setup of LinkPointScaleProbe.Run (the navigator needs its pages registered; the fonts and the advisor objects exist).
		// The legacy text tables (Lang.menu, Lang.inter, ...): as DrawRecordProbe does (Program.cs 199 and 228).
		LanguageManager.Instance.SetLanguage(GameCulture.DefaultCulture);
		Lang.InitializeLegacyLocalization();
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

		Run_Toggles();
		Run_Options();
	}

	// The Rust inputs of ingame_options_e.rs `input()` (the default state, category 0): screen 1920 x 1080, mouse at (0, 0), no
	// click. IngameOptions.Draw (IngameOptions.cs 113-1467) records the tabs 2900 + n and the right rows 2930 + k (cs 1437-1455),
	// and writes the Shortcuts values (cs 197, 370, 448-1375, 1457). A point the draw does not record keeps the sentinel and is
	// not printed; the Shortcuts value is printed only when the draw changed it from the sentinel.
	private const float Sentinel = -12345f;

	private static void Run_Options()
	{
		// Textures the options draw reads that the probe does not load (vanilla LoadTextures names, request mode 1).
		TextureAssets.InventoryBack13 = Terraria.Main.Assets.Request<Texture2D>("Images\\Inventory_Back13", (ReLogic.Content.AssetRequestMode)1);
		TextureAssets.ColorBar = Terraria.Main.Assets.Request<Texture2D>("Images\\ColorBar", (ReLogic.Content.AssetRequestMode)1);
		TextureAssets.ColorBlip = Terraria.Main.Assets.Request<Texture2D>("Images\\ColorBlip", (ReLogic.Content.AssetRequestMode)1);
		TextureAssets.ColorHighlight = Terraria.Main.Assets.Request<Texture2D>("Images\\UI\\Slider_Highlight", (ReLogic.Content.AssetRequestMode)1);
		TextureAssets.ColorSlider = Terraria.Main.Assets.Request<Texture2D>("Images\\ColorSlider", (ReLogic.Content.AssetRequestMode)1);
		Console.WriteLine("[lp] tex Images/ColorBar " + TextureAssets.ColorBar.Value.Width + "x" + TextureAssets.ColorBar.Value.Height);
		Console.WriteLine("[lp] tex Images/ColorSlider " + TextureAssets.ColorSlider.Value.Width + "x" + TextureAssets.ColorSlider.Value.Height);
		Console.WriteLine("[lp] check lang.menu null=" + (Lang.menu == null) + " menu99=" + (Lang.menu != null && Lang.menu.Length > 99 ? Lang.menu[99].Value : "-"));
		Console.WriteLine("[lp] tex Images/Inventory_Back13 " + TextureAssets.InventoryBack13.Value.Width + "x" + TextureAssets.InventoryBack13.Value.Height);
		FieldInfo scaleField = typeof(Terraria.Main).GetField("_uiScaleUsed", BindingFlags.Static | BindingFlags.NonPublic);
		Terraria.Main.screenWidth = 1920;
		Terraria.Main.screenHeight = 1080;
		Terraria.Main.mouseX = 0;
		Terraria.Main.mouseY = 0;
		Terraria.Main.mouseText = false;
		Terraria.Main.mouseLeft = false;
		Terraria.Main.mouseLeftRelease = false;
		Terraria.Main.mouseRight = false;
		Terraria.Main.mouseRightRelease = false;
		foreach (double s in Scales)
		{
			// A fresh state per scale (the Rust test starts each draw from the default state): IngameOptions.Open resets the
			// category and the bar and row animation state that the draw carries from one frame to the next.
			IngameOptions.Open();
			scaleField.SetValue(null, (float)s);
			Terraria.Main.screenWidth = 1920;
			Terraria.Main.screenHeight = 1080;
			Terraria.Main.mouseX = 0;
			Terraria.Main.mouseY = 0;
			Console.WriteLine("[lp] scale=" + S(s) + " ui=" + F(Terraria.Main.UIScale) + " max=" + F(Terraria.Main.instance.UIScaleMax));
			for (int id = 2900; id < 2960; id++)
			{
				if (UILinkPointNavigator.Points.TryGetValue(id, out var point)) point.Position = new Vector2(Sentinel, Sentinel);
			}
			UILinkPointNavigator.Shortcuts.INGAMEOPTIONS_BUTTONS_LEFT = (int)Sentinel;
			UILinkPointNavigator.Shortcuts.INGAMEOPTIONS_BUTTONS_RIGHT = (int)Sentinel;
			UILinkPointNavigator.Shortcuts.OPTIONS_BUTTON_SPECIALFEATURE = (int)Sentinel;
			Terraria.Main.spriteBatch.Begin();
			try
			{
				try
				{
					IngameOptions.Draw(Terraria.Main.instance, Terraria.Main.spriteBatch);
				}
				catch (NullReferenceException e) when (e.StackTrace != null && e.StackTrace.Contains("DrawMouseOver"))
				{
					// The hover pass at the end of the draw (IngameOptions.cs 1462: Main.DrawMouseOver, the item and resource hovers)
					// throws in this headless run (its managers are not set up). The producers (cs 197-1457) are before it, so
					// the points and the Shortcuts are complete; the hover pass records no link points at mouse (0, 0).
					Console.WriteLine("[lp] note scale=" + S(s) + " DrawMouseOver skipped after the producers (NRE, headless)");
				}
			}
			finally
			{
				Terraria.Main.spriteBatch.End();
			}
			for (int id = 2900; id < 2960; id++)
			{
				if (!UILinkPointNavigator.Points.TryGetValue(id, out var point)) continue;
				Vector2 p = point.Position;
				if (p.X == Sentinel && p.Y == Sentinel) continue;
				Console.WriteLine("[lp] scale=" + S(s) + " id=" + id + " pos=" + F(p.X) + "," + F(p.Y));
			}
			int left = UILinkPointNavigator.Shortcuts.INGAMEOPTIONS_BUTTONS_LEFT;
			int right = UILinkPointNavigator.Shortcuts.INGAMEOPTIONS_BUTTONS_RIGHT;
			int special = UILinkPointNavigator.Shortcuts.OPTIONS_BUTTON_SPECIALFEATURE;
			if (left != (int)Sentinel) Console.WriteLine("[lp] scale=" + S(s) + " shortcut=INGAMEOPTIONS_BUTTONS_LEFT value=" + left);
			if (right != (int)Sentinel) Console.WriteLine("[lp] scale=" + S(s) + " shortcut=INGAMEOPTIONS_BUTTONS_RIGHT value=" + right);
			if (special != (int)Sentinel) Console.WriteLine("[lp] scale=" + S(s) + " shortcut=OPTIONS_BUTTON_SPECIALFEATURE value=" + special);
		}
	}

	// The Rust inputs of crafting_pips.rs (`write_toggle_dump`): craftX 1000, craftY 300 (the grid toggle) and toggleNearbyX 1000,
	// toggleNearbyY 340 (the chest toggle, Main.cs 42620: num67 + 40). The mouse is at (0, 0): no hover in either toggle.
	private static void Run_Toggles()
	{
		// The toggle arrays are not in DrawRecordProbe's texture set: load them as vanilla's AssetInitializer does (AssetInitializer
		// 548-568: "Images\\UI\\ChestCraft_" + n and "Images\\UI\\Craft_Toggle_" + n, AssetRequestMode 1 as the probe's other loads).
		for (int n = 0; n < TextureAssets.CraftToggle.Length; n++) TextureAssets.CraftToggle[n] = Terraria.Main.Assets.Request<Texture2D>("Images\\UI\\Craft_Toggle_" + n, (ReLogic.Content.AssetRequestMode)1);
		for (int n = 0; n < TextureAssets.ChestCraft.Length; n++) TextureAssets.ChestCraft[n] = Terraria.Main.Assets.Request<Texture2D>("Images\\UI\\ChestCraft_" + n, (ReLogic.Content.AssetRequestMode)1);
		TextureAssets.BlackTile = Terraria.Main.Assets.Request<Texture2D>("Images\\Black_Tile", (ReLogic.Content.AssetRequestMode)1);
		Console.WriteLine("[lp] tex Images/UI/Craft_Toggle_0 " + TextureAssets.CraftToggle[0].Value.Width + "x" + TextureAssets.CraftToggle[0].Value.Height);
		Console.WriteLine("[lp] tex Images/UI/ChestCraft_0 " + TextureAssets.ChestCraft[0].Value.Width + "x" + TextureAssets.ChestCraft[0].Value.Height);

		FieldInfo scaleField = typeof(Terraria.Main).GetField("_uiScaleUsed", BindingFlags.Static | BindingFlags.NonPublic);
		Terraria.Main.mouseX = 0;
		Terraria.Main.mouseY = 0;
		Terraria.Main.mouseText = false;
		Terraria.Main.mouseLeft = false;
		Terraria.Main.mouseLeftRelease = false;
		Terraria.Main.mouseRight = false;
		Terraria.Main.mouseRightRelease = false;

		foreach (double s in Scales)
		{
			scaleField.SetValue(null, (float)s);
			Console.WriteLine("[lp] scale=" + S(s) + " ui=" + F(Terraria.Main.UIScale) + " max=" + F(Terraria.Main.instance.UIScaleMax));
			UILinkPointNavigator.Points[11001].Position = Vector2.Zero;
			UILinkPointNavigator.Points[11003].Position = Vector2.Zero;
			Terraria.Main.spriteBatch.Begin();
			try
			{
				CraftingUI.DrawGridToggle(Terraria.Main.spriteBatch, 1000, 300, 11001);
				CraftingUI.DrawCraftFromNearbyChestsToggle(Terraria.Main.spriteBatch, 1000, 340, 11003);
			}
			finally
			{
				Terraria.Main.spriteBatch.End();
			}
			foreach (int id in new[] { 11001, 11003 })
			{
				Vector2 p = UILinkPointNavigator.Points[id].Position;
				Console.WriteLine("[lp] scale=" + S(s) + " id=" + id + " pos=" + F(p.X) + "," + F(p.Y));
			}
		}
	}
}
