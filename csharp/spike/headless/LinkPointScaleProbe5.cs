// plan 71, probe pass E3e (2026-12-17): prints the real sizes of the textures the hair window (9c5b), the NPC chat (9c6)
// and the crafting slots (9c5) read, so the Rust fixtures can be checked against the install. Size-only: no producer is drawn
// here. Entry: LinkPointScaleProbe5Program.Main (csc -main), with DrawRecordProbe.cs for DrawProbeGame. Built and run through
// tools/build-linkpoint-probe5.sh from a scratch run folder; never in the real saves or the sandbox.
// Output lines (prefix "[lp5] "): "[lp5] tex <name> <w>x<h>" (a texture that fails to load prints "missing").
using System;
using System.IO;
using System.Reflection;
using Microsoft.Xna.Framework.Graphics;
using Terraria.Achievements;
using Terraria.GameContent;
using Terraria.GameInput;
using Terraria.Initializers;
using Terraria.Localization;
using Terraria.UI;
using Terraria.UI.Gamepad;

namespace Terraria.PortDiag;

public static class LinkPointScaleProbe5Program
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

	private static void Print(string name, Texture2D tex)
	{
		Console.WriteLine("[lp5] tex " + name + " " + (tex == null ? "missing" : tex.Width + "x" + tex.Height));
	}

	private static void Run()
	{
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

		// Hair window (9c5b) and its colour pickers: the names the Rust constants use (hair_window.rs HAIR_BACK; hair_window_picker.rs
		// HUE, SLIDER, BAR, BLIP, HIGHLIGHT; controls_items.rs HIGHLIGHT and BLIP).
		string[] names = {
			"Images\\HairStyleBack", "Images\\Hue", "Images\\ColorBar", "Images\\ColorSlider", "Images\\ColorBlip",
			"Images\\UI\\Slider_Highlight", "Images\\Inventory_Back13", "Images\\Inventory_Back24",
			"Images\\UI\\CharCreation\\CategoryPanelHighlight", "Images\\Coin_0",
		};
		foreach (string n in names)
		{
			Texture2D tex = null;
			try
			{
				tex = Terraria.Main.Assets.Request<Texture2D>(n, (ReLogic.Content.AssetRequestMode)1).Value;
			}
			catch (Exception)
			{
				tex = null;
			}
			Print(n, tex);
		}
		Console.WriteLine("[lp5] done");
	}
}
