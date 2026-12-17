// plan 71, probe pass E3b (2026-12-17): the vanilla producer dumps of group 1 (defense 1557, emote 309, bestiary 310, page icons
// 305-307, PvP 1550-1556) at UI scales 1.0, 1.5 and 2.0. Same recorder as LinkPointScaleProbe.cs (copied, not shared).
// Output prefix "[lp2] ". Entry LinkPointScaleProbe2Program.Main; built by tools/build-linkpoint-probe2.sh.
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

public static class LinkPointScaleProbe2Program
{
	private static readonly double[] Scales = { 1.0, 1.5, 2.0 };

	// The canonical id order of the dump (set or unset): the Rust dump uses the same list.
	private static readonly int[] Ids = { 1557, 309, 310, 305, 306, 307, 1550, 1551, 1552, 1553, 1554, 1555, 1556 };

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

	private static string F(float v)
	{
		return v.ToString("R", CultureInfo.InvariantCulture);
	}

	private static void Run()
	{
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

		Run_Group1();
	}

	private static void Tex(string name, Texture2D t)
	{
		Console.WriteLine("[lp2] tex " + name + " " + t.Width + "x" + t.Height);
	}

	private static void Run_Group1()
	{
		// The texture table (AssetInitializer.LoadTextures, mode 1, as DrawRecordProbe does): the inventory, emote, bestiary
		// and PvP sheets are loaded there. It stops at its minimap step, after every texture assignment (the same stop).
		if (Terraria.Main.instance.waterfallManager == null) Terraria.Main.instance.waterfallManager = new WaterfallManager();
		try
		{
			typeof(AssetInitializer).GetMethod("LoadTextures", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (ReLogic.Content.AssetRequestMode)1 });
		}
		catch (Exception e)
		{
			Console.WriteLine("[lp2] LoadTextures stopped (expected at the minimap step): " + e.InnerException?.GetType().Name);
		}
		Tex("Images/Extra_58", TextureAssets.Extra[58].Value);
		Tex("Images/Inventory_Back", TextureAssets.InventoryBack.Value);
		Tex("Images/UI/Emotes", TextureAssets.EmoteMenuButton.Value);
		Tex("Images/UI/Bestiary", TextureAssets.BestiaryMenuButton.Value);
		for (int i = 0; i <= 10; i++) Tex("Images/UI/DisplaySlots_" + i, TextureAssets.EquipPage[i].Value);
		for (int i = 0; i <= 2; i++) Tex("Images/UI/PVP_" + i, TextureAssets.Pvp[i].Value);

		FieldInfo scaleField = typeof(Terraria.Main).GetField("_uiScaleUsed", BindingFlags.Static | BindingFlags.NonPublic);
		MethodInfo defense = typeof(Terraria.Main).GetMethod("DrawDefenseCounter", BindingFlags.Static | BindingFlags.NonPublic);
		MethodInfo emote = typeof(Terraria.Main).GetMethod("DrawEmoteBubblesButton", BindingFlags.Static | BindingFlags.NonPublic);
		MethodInfo bestiary = typeof(Terraria.Main).GetMethod("DrawBestiaryIcon", BindingFlags.Static | BindingFlags.NonPublic);
		MethodInfo page = typeof(Terraria.Main).GetMethod("DrawPageIcons", BindingFlags.Static | BindingFlags.NonPublic);
		MethodInfo pvp = typeof(Terraria.Main).GetMethod("DrawPVPIcons", BindingFlags.Static | BindingFlags.NonPublic);
		int savedNetMode = Terraria.Main.netMode;

		// The Rust inputs of inventory_icons.rs: the inventory at (1000, 100) scale 0.85, defence 20, classic; the page icons at
		// yPos 100 on screen 1152; the menu buttons with no chest and no edit; the PvP icons on net mode 1 (ShouldPVPDraw),
		// page 0, player not hostile, team 0. The mouse is at (0, 0) and nothing is carried.
		Terraria.Main.player[0].statDefense = 20;
		Terraria.Main.screenWidth = 1152;
		Terraria.Main.mouseX = 0;
		Terraria.Main.mouseY = 0;
		Terraria.Main.mouseText = false;
		Terraria.Main.mouseLeft = false;
		Terraria.Main.mouseLeftRelease = false;
		Terraria.Main.mouseItem = new Item();
		Terraria.Main.EquipPage = 0;
		Terraria.Main.EquipPageSelected = 0;
		Terraria.Main.CaptureModeDisabled = false;
		Terraria.Main.editChest = false;
		Terraria.Main.player[0].hostile = false;
		Terraria.Main.player[0].team = 0;

		foreach (double s in Scales)
		{
			scaleField.SetValue(null, (float)s);
			string sc = s.ToString("R", CultureInfo.InvariantCulture);
			Console.WriteLine("[lp2] scale=" + sc + " ui=" + F(Terraria.Main.UIScale) + " max=" + F(Terraria.Main.instance.UIScaleMax));
			foreach (int id in Ids) UILinkPointNavigator.Points[id].Position = new Vector2(float.NaN, float.NaN);

			Terraria.Main.netMode = 0;
			Terraria.Main.inventoryScale = 0.85f;
			Terraria.Main.spriteBatch.Begin();
			try
			{
				defense.Invoke(null, new object[] { 1000, 100 });
				emote.Invoke(null, new object[] { 0, 0 });
				bestiary.Invoke(null, new object[] { 0, 0 });
				page.Invoke(null, new object[] { 100 });
				Terraria.Main.netMode = 1;
				pvp.Invoke(null, null);
			}
			finally
			{
				Terraria.Main.netMode = savedNetMode;
				Terraria.Main.spriteBatch.End();
			}
			foreach (int id in Ids)
			{
				Vector2 p = UILinkPointNavigator.Points[id].Position;
				string v = float.IsNaN(p.X) ? "unset" : F(p.X) + "," + F(p.Y);
				Console.WriteLine("[lp2] scale=" + sc + " id=" + id + " pos=" + v);
			}
		}
	}
}
