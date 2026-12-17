// plan 71, probe pass E3d (2026-12-17): the vanilla producer dumps of group 2 (builder toggles 6000+, info icons 1558+) at UI
// scales 1.0, 1.5 and 2.0, and an attempt at the inventory-level producers (buffs 9000+, advisor 1570, stack 301, sort 302)
// through Main.DrawInventory. Same recorder as LinkPointScaleProbe2.cs (copied, not shared). Output prefix "[lp4] ".
// Entry LinkPointScaleProbe4Program.Main; built by tools/build-linkpoint-probe4.sh.
//
// Each case runs one vanilla draw with the Main and Player inputs of the Rust test of the same producer (screen 1152 x 864,
// mouse (300, 200), UI scale set through the private `_uiScaleUsed`, the effective value printed). The recorder: the points of
// the case are set to a NaN sentinel before the draw and read back after it (SetPosition stores Position * Main.UIScale), and
// the two shortcut counters are reset before and read after.
//
// Cases (instance methods are called on Main.instance by reflection):
//   builder_all   DrawBuilderAccToggles(10, 77) with playerInventory, every builder accessory and the torch swapper unlocked,
//                 builderAccStatus = [0,1,0,1,1,2,3,0,1,1,1,0] (cs 48663-48940, DrawBlockReplacementIcon 43627, DrawTorchBiomeSwapIcon 43667)
//   builder_ruler same with only the ruler on (no torch swapper)
//   info_closed   DrawInfoAccs (48048) with the inventory closed: watch 3 and compass 1 (the icon row, no inventory)
//   info_open     DrawInfoAccs with the inventory open (horizontal icons, screen height 864 >= 820)
//   inventory     Main.DrawInventory (42072) with playerInventory, default player: whatever it records (301, 302, 1570, 9000+)
//                 or the exception it stops at (printed, not hidden)
//
// Output lines:
//   [lp4] tex <name> <w>x<h>
//   [lp4] scale=<s> ui=<effective> max=<UIScaleMax>
//   [lp4] scale=<s> case=<c> id=<point> pos=<x>,<y>|unset
//   [lp4] scale=<s> case=<c> BUILDERACCCOUNT=<n> INFOACCCOUNT=<n>
//   [lp4] scale=<s> case=<c> threw=<type>            (only for the inventory case when it stops)
// The Rust dump (trs_ui `write_group2_linkpoint_dump`, TRS_LINKPOINT_DUMP4) prints the same lines from the stored values.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.IO;
using System.Reflection;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Terraria.Achievements;
using Terraria.GameContent;
using Terraria.GameInput;
using Terraria.Initializers;
using Terraria.Localization;
using Terraria.UI.Gamepad;

namespace Terraria.PortDiag;

public static class LinkPointScaleProbe4Program
{
	private static readonly double[] Scales = { 1.0, 1.5, 2.0 };

	// The builder ids 6000-6011 and the info ids 1558-1569 (the canonical order of the dump).
	private static readonly int[] BuilderIds = { 6000, 6001, 6002, 6003, 6004, 6005, 6006, 6007, 6008, 6009, 6010, 6011 };
	private static readonly int[] InfoIds = { 1558, 1559, 1560, 1561, 1562, 1563, 1564, 1565, 1566, 1567, 1568, 1569 };
	private static readonly int[] InventoryIds = { 301, 302, 1570, 9000, 9001, 9002, 9003, 9004, 9005, 9006, 9007, 9008, 9009, 9010, 9011, 9012, 9013, 9014, 9015 };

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
		// The legacy text tables (Lang.inter, used by the inventory and the info icons): as LinkPointScaleProbe3.cs does.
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
		Terraria.Main.AchievementAdvisor.LoadContent();
		typeof(AssetInitializer).GetMethod("LoadFonts", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (ReLogic.Content.AssetRequestMode)1 });
		PlayerInput.Initialize();
		PlayerInput.Triggers.Initialize();
		UILinksInitializer.Load();

		Run_Group2();
	}

	private static void Tex(string name, Texture2D t)
	{
		Console.WriteLine("[lp4] tex " + name + " " + (t == null ? "null" : t.Width + "x" + t.Height));
	}

	private static void Run_Group2()
	{
		// The texture table (AssetInitializer.LoadTextures, mode 1, as in E3b): stops at its minimap step after every assignment.
		if (Terraria.Main.instance.waterfallManager == null) Terraria.Main.instance.waterfallManager = new WaterfallManager();
		try
		{
			typeof(AssetInitializer).GetMethod("LoadTextures", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (ReLogic.Content.AssetRequestMode)1 });
		}
		catch (Exception e)
		{
			Console.WriteLine("[lp4] LoadTextures stopped (expected at the minimap step): " + e.InnerException?.GetType().Name);
		}
		Tex("Images/UI/BuilderIcons", TextureAssets.BuilderAcc.Value);
		Tex("Images/UI/BlockReplace_0", TextureAssets.blockReplaceIcon[0].Value);
		Tex("Images/Extra_211", TextureAssets.Extra[211].Value);
		for (int i = 0; i <= 13; i++) Tex("Images/UI/InfoIcon_" + i, TextureAssets.InfoIcon[i].Value);

		FieldInfo scaleField = typeof(Terraria.Main).GetField("_uiScaleUsed", BindingFlags.Static | BindingFlags.NonPublic);
		MethodInfo builder = typeof(Terraria.Main).GetMethod("DrawBuilderAccToggles", BindingFlags.Instance | BindingFlags.NonPublic);
		MethodInfo info = typeof(Terraria.Main).GetMethod("DrawInfoAccs", BindingFlags.Instance | BindingFlags.NonPublic);
		MethodInfo inventory = typeof(Terraria.Main).GetMethod("DrawInventory", BindingFlags.Instance | BindingFlags.NonPublic);
		int savedNetMode = Terraria.Main.netMode;

		// The shared inputs (the Rust fixture of inworld2.rs): screen 1152 x 864, mouse (300, 200), no hover, nothing carried,
		// the map minimap on (style 1), time 0 in the day, no chest, no sign, no NPC chat.
		Terraria.Main.screenWidth = 1152;
		Terraria.Main.screenHeight = 864;
		Terraria.Main.mouseX = 300;
		Terraria.Main.mouseY = 200;
		Terraria.Main.mouseText = false;
		Terraria.Main.mouseLeft = false;
		Terraria.Main.mouseLeftRelease = false;
		Terraria.Main.mouseItem = new Item();
		Terraria.Main.mapEnabled = true;
		Terraria.Main.mapStyle = 1;
		Terraria.Main.dayTime = true;
		Terraria.Main.time = 0.0;
		Terraria.Main.mouseTextColor = 230;
		Terraria.Main.inventoryScale = 0.85f;
		Terraria.Main.npcChatText = "";
		Terraria.Main.editChest = false;
		Terraria.Main.player[0].chest = -1;
		Terraria.Main.player[0].sign = -1;
		Terraria.Main.player[0].position = new Vector2(6000f, 4500f);
		// The world arrays of Main.Initialize (Main.cs 6835-6853) that the inventory's nearby-chest and recipe code reads: no world is
		// loaded, so they are empty objects (no active entries), the same state as the Rust fixture (no chests, no projectiles).
		for (int n = 0; n < 1001; n++) { Terraria.Main.projectile[n] = new Projectile(); Terraria.Main.projectile[n].whoAmI = n; }
		for (int l = 0; l < Terraria.Main.npc.Length; l++) { if (Terraria.Main.npc[l] == null) { Terraria.Main.npc[l] = new NPC(); Terraria.Main.npc[l].whoAmI = l; } }
		for (int k = 0; k < 401; k++) { if (Terraria.Main.item[k] == null) { Terraria.Main.item[k] = new WorldItem(); Terraria.Main.item[k].whoAmI = k; } }
		// Main.DrawInventory calls CreativeMenu.Draw, whose Initialize needs the creative power textures (not loaded here: the texture
		// table stops early). With the default difficulty (not 3, the creative setting) Draw only sets Enabled = false after Initialize,
		// so the flag is set and Initialize is skipped: the creative strip is not drawn in vanilla either for this player.
		typeof(global::Terraria.GameContent.Creative.CreativeUI).GetField("_initialized", BindingFlags.Instance | BindingFlags.NonPublic).SetValue(Terraria.Main.CreativeMenu, true);
		Terraria.Main.player[0].width = 20;
		Terraria.Main.player[0].height = 42;

		// Cases: each sets the player and the inventory flag, then runs the draw at each scale.
		Case(builder, info, inventory, "builder_all", true, Setup_BuilderAll, scaleField, savedNetMode);
		Case(builder, info, inventory, "builder_ruler", true, Setup_BuilderRuler, scaleField, savedNetMode);
		Case(builder, info, inventory, "info_closed", false, Setup_InfoOnly, scaleField, savedNetMode);
		Case(builder, info, inventory, "info_open", true, Setup_InfoOnly, scaleField, savedNetMode);
		Case(builder, info, inventory, "inventory", true, Setup_Inventory, scaleField, savedNetMode);
		Case(builder, info, inventory, "buffs", true, Setup_Buffs, scaleField, savedNetMode);
		Case(builder, info, inventory, "advisor_narrow", true, Setup_AdvisorNarrow, scaleField, savedNetMode);
		RunSlots(scaleField);
	}

	private static void Setup_BuilderAll()
	{
		var p = Terraria.Main.player[0];
		p.InfoAccMechShowWires = true;
		p.rulerLine = true;
		p.rulerGrid = true;
		p.autoActuator = true;
		p.autoPaint = true;
		p.unlockedBiomeTorches = true;
		p.builderAccStatus = new int[] { 0, 1, 0, 1, 1, 2, 3, 0, 1, 1, 1, 0 };
	}

	private static void Setup_BuilderRuler()
	{
		var p = Terraria.Main.player[0];
		p.InfoAccMechShowWires = false;
		p.rulerLine = true;
		p.rulerGrid = false;
		p.autoActuator = false;
		p.autoPaint = false;
		p.unlockedBiomeTorches = false;
		p.builderAccStatus = new int[12];
	}

	private static void Setup_InfoOnly()
	{
		var p = Terraria.Main.player[0];
		p.InfoAccMechShowWires = false;
		p.rulerLine = false;
		p.rulerGrid = false;
		p.autoActuator = false;
		p.autoPaint = false;
		p.unlockedBiomeTorches = false;
		p.builderAccStatus = new int[12];
		p.accWatch = 3;
		p.accCompass = 1;
	}

	private static bool _recipesSet;

	// The buff block (EquipPage 2, cs 42243): the Rust fixture's eight buffs in slots 0-7 (types 1-8), the map style 0, the screen 1152 x 864.
	private static void Setup_Buffs()
	{
		Setup_Inventory();
		// The page is kept by the tab code (DrawInventory: EquipPage = EquipPageSelected when EquipPage is -1, Main.cs 43975): the
		// selected page is 2 and the draw sets the page from it.
		Terraria.Main.EquipPageSelected = 2;
		Terraria.Main.EquipPage = -1;
		Terraria.Main.mapStyle = 0;
		var p = Terraria.Main.player[0];
		for (int k = 0; k < p.buffType.Length; k++) { p.buffType[k] = 0; p.buffTime[k] = 0; }
		for (int k = 0; k < 8; k++) { p.buffType[k] = k + 1; p.buffTime[k] = 3600; }
	}

	// The advisor card in the inventory (cs 42455, the card is drawn in the slot grid when CanDrawAboveCoins is false): the screen is
	// 800 x 600 (below 1000 wide), the other inputs as the inventory case.
	private static void Setup_AdvisorNarrow()
	{
		Setup_Inventory();
		Terraria.Main.screenWidth = 800;
		Terraria.Main.screenHeight = 600;
	}

	private static void Setup_Inventory()
	{
		Setup_InfoOnly();
		// The page is the start page (the buff case sets page 2 after this call; the tab code keeps the selected page otherwise).
		Terraria.Main.EquipPageSelected = 0;
		Terraria.Main.EquipPage = 0;
		// No world is loaded: the nearby-chest scan (GetBanksInRangeOf, Main.tile is not allocated) runs over no tiles, the same
		// result as an empty map with no chests (the Rust fixture has no chests). WorldGen.InWorld is false for every tile.
		Terraria.Main.maxTilesX = 0;
		Terraria.Main.maxTilesY = 0;
		if (!_recipesSet)
		{
			// The item data of Main.Initialize (6620 ContentSamples, 6878 Initialize_Items, 6783 the recipes), as far as the inventory needs it.
			typeof(Terraria.Main).GetMethod("Initialize_Items", BindingFlags.Static | BindingFlags.NonPublic).Invoke(null, null);
			Terraria.ID.ContentSamples.Initialize();
			Terraria.Map.MapHelper.Initialize();
			for (int j = 0; j < Recipe.maxRecipes; j++) Terraria.Main.recipe[j] = new Recipe();
			Recipe.SetupRecipeGroups();
			Recipe.SetupRecipes();
			_recipesSet = true;
		}
	}

	private static void Case(MethodInfo builder, MethodInfo info, MethodInfo inventory, string name, bool playerInventory, Action setup, FieldInfo scaleField, int savedNetMode)
	{
		foreach (double s in Scales)
		{
			scaleField.SetValue(null, (float)s);
			string sc = s.ToString("R", CultureInfo.InvariantCulture);
			Console.WriteLine("[lp4] scale=" + sc + " ui=" + F(Terraria.Main.UIScale) + " max=" + F(Terraria.Main.instance.UIScaleMax));

			// The case's own inputs, set fresh each time (the draws write the builder status on a click only; none here).
			Terraria.Main.playerInventory = playerInventory;
			setup();
			Terraria.Main.netMode = 0;
			Terraria.Main.mouseX = 300;
			Terraria.Main.mouseY = 200;
			Terraria.Main.mouseLeft = false;
			Terraria.Main.mouseLeftRelease = false;
			UILinkPointNavigator.Shortcuts.BUILDERACCCOUNT = 0;
			UILinkPointNavigator.Shortcuts.INFOACCCOUNT = 0;
			foreach (int id in BuilderIds) SetSentinel(id);
			foreach (int id in InfoIds) SetSentinel(id);
			foreach (int id in InventoryIds) SetSentinel(id);

			string threw = null;
			Terraria.Main.spriteBatch.Begin();
			try
			{
				if (name.StartsWith("builder"))
				{
					builder.Invoke(Terraria.Main.instance, new object[] { new Vector2(10f, 77f) });
				}
				else if (name.StartsWith("info"))
				{
					info.Invoke(Terraria.Main.instance, null);
				}
				else
				{
					inventory.Invoke(Terraria.Main.instance, null);
				}
			}
			catch (Exception e)
			{
				Exception inner = e.InnerException ?? e;
				threw = inner.GetType().Name;
				if (s == 1.0)
				{
					string[] frames = (inner.StackTrace ?? "").Split('\n');
					for (int f = 0; f < frames.Length && f < 12; f++) Console.WriteLine("[lp4] " + name + " frame " + frames[f].Trim());
				}
			}
			finally
			{
				Terraria.Main.netMode = savedNetMode;
				Terraria.Main.spriteBatch.End();
			}

			int[] ids = name.StartsWith("builder") ? BuilderIds : name.StartsWith("info") ? InfoIds : InventoryIds;
			foreach (int id in ids) PrintPoint(sc, name, id);
			Console.WriteLine("[lp4] scale=" + sc + " case=" + name + " BUILDERACCCOUNT=" + UILinkPointNavigator.Shortcuts.BUILDERACCCOUNT + " INFOACCCOUNT=" + UILinkPointNavigator.Shortcuts.INFOACCCOUNT + " BUFFS_DRAWN=" + UILinkPointNavigator.Shortcuts.BUFFS_DRAWN + " EquipPage=" + Terraria.Main.EquipPage);
			if (threw != null) Console.WriteLine("[lp4] scale=" + sc + " case=" + name + " threw=" + threw);
		}
	}

	// Slot points (ItemSlot.Draw, ItemSlot.cs 2082-2786): one draw per (context, slot) with an empty item, at the position the
	// DrawInventory caller uses (20, 20). Every registered link point is cleared before the draw and the ones the draw set are
	// printed (id and stored position), so the dump shows the id that GetGamepadPointForSlot chose as well as the position.
	private static void RunSlots(FieldInfo scaleField)
	{
		var player = Terraria.Main.player[0];
		Terraria.Main.playerInventory = true;
		Terraria.Main.screenWidth = 1152;
		Terraria.Main.screenHeight = 864;
		Terraria.Main.inventoryScale = 0.85f;
		Terraria.Main.mouseX = 300;
		Terraria.Main.mouseY = 200;
		Terraria.Main.netMode = 0;
		var cases = new (string Name, int Context, Func<Item[]> Array, int[] Slots)[]
		{
			("inventory", 0, () => player.inventory, new[] { 0, 9, 10, 49 }),
			("coins", 1, () => player.inventory, new[] { 50, 53 }),
			("ammo", 2, () => player.inventory, new[] { 54, 57 }),
			("armor", 8, () => player.armor, new[] { 0, 9, 10 }),
			("armor_social", 10, () => player.armor, new[] { 10, 19 }),
			("dye", 12, () => player.dye, new[] { 0, 9 }),
			("miscdyes", 33, () => player.miscDyes, new[] { 0, 2 }),
			("chest", 4, () => AirArray(40), new[] { 0, 5 }),
			("bank", 3, () => AirArray(40), new[] { 0, 5 }),
			("bank32", 32, () => AirArray(40), new[] { 0, 5 }),
			("shop", 15, () => AirArray(40), new[] { 0, 5 }),
			("hotbar", 13, () => player.inventory, new[] { 3 }),
			("trash", 6, () => AirArray(1), new[] { 0 }),
			("reforge", 5, () => AirArray(1), new[] { 0 }),
			("guide", 7, () => AirArray(1), new[] { 0 }),
		};
		foreach (double s in Scales)
		{
			scaleField.SetValue(null, (float)s);
			string sc = s.ToString("R", CultureInfo.InvariantCulture);
			foreach (var c in cases)
			{
				foreach (int slot in c.Slots)
				{
					var keys = new System.Collections.Generic.List<int>(UILinkPointNavigator.Points.Keys);
					foreach (int k in keys) UILinkPointNavigator.Points[k].Position = new Vector2(float.NaN, float.NaN);
					Terraria.Main.spriteBatch.Begin();
					string threw = null;
					try
					{
						Terraria.UI.ItemSlot.Draw(Terraria.Main.spriteBatch, c.Array(), c.Context, slot, new Vector2(20f, 20f));
					}
					catch (Exception e)
					{
						threw = (e.InnerException ?? e).GetType().Name;
						if (s == 1.0) { string[] fr = ((e.InnerException ?? e).StackTrace ?? "").Split('\n'); for (int f = 0; f < fr.Length && f < 2; f++) Console.WriteLine("[lp4] slot_" + c.Name + " frame " + fr[f].Trim()); }
					}
					finally
					{
						Terraria.Main.spriteBatch.End();
					}
					var set = new System.Collections.Generic.List<int>();
					foreach (int k in keys) if (!float.IsNaN(UILinkPointNavigator.Points[k].Position.X)) set.Add(k);
					set.Sort();
					if (set.Count == 0) Console.WriteLine("[lp4] scale=" + sc + " case=slot_" + c.Name + " slot=" + slot + " none");
					foreach (int k in set)
					{
						Vector2 p = UILinkPointNavigator.Points[k].Position;
						Console.WriteLine("[lp4] scale=" + sc + " case=slot_" + c.Name + " slot=" + slot + " id=" + k + " pos=" + F(p.X) + "," + F(p.Y));
					}
					if (threw != null) Console.WriteLine("[lp4] scale=" + sc + " case=slot_" + c.Name + " slot=" + slot + " threw=" + threw);
				}
			}
		}
	}

	// Empty items (ItemSlot.Draw reads inv[slot] and needs an Item object there, as the player's arrays have).
	private static Item[] AirArray(int n)
	{
		var a = new Item[n];
		for (int i = 0; i < n; i++) a[i] = new Item();
		return a;
	}

	private static void SetSentinel(int id)
	{
		if (UILinkPointNavigator.Points.ContainsKey(id)) UILinkPointNavigator.Points[id].Position = new Vector2(float.NaN, float.NaN);
	}

	private static void PrintPoint(string sc, string name, int id)
	{
		if (!UILinkPointNavigator.Points.ContainsKey(id))
		{
			Console.WriteLine("[lp4] scale=" + sc + " case=" + name + " id=" + id + " pos=unregistered");
			return;
		}
		Vector2 p = UILinkPointNavigator.Points[id].Position;
		string v = float.IsNaN(p.X) ? "unset" : F(p.X) + "," + F(p.Y);
		Console.WriteLine("[lp4] scale=" + sc + " case=" + name + " id=" + id + " pos=" + v);
	}
}
