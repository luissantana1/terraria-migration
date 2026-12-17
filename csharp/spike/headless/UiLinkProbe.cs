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
using Terraria.Achievements;
using Terraria.GameContent.Creative;
using Terraria.GameContent.UI;
using Terraria.GameInput;
using Terraria.Initializers;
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
		string pagesPath = Environment.GetEnvironmentVariable("UI_LINK_PAGES_SCRIPT");
		if (!string.IsNullOrEmpty(pagesPath))
		{
			RunPagesProbe(pagesPath);
			return;
		}
		string path = Environment.GetEnvironmentVariable("UI_LINK_SCRIPT");
		if (string.IsNullOrEmpty(path)) throw new InvalidOperationException("UI_LINK_SCRIPT or UI_LINK_PAGES_SCRIPT must be set");
		RunProbe(path);
	}

	// plan 71, sub-steps 9c4a and 9c4b: the page fixture (ui_link_pages_script.tsv). Vanilla's own UILinksInitializer.Load
	// builds the pages; each state row sets the Main and Player values it can (the read-back line shows what vanilla really
	// holds), runs UpdateEvent of each page of the twelve (0, 1, 2, 3, 7, 8, 16, 17, 18, 19, 20, 21, in id order) that is
	// valid (IsValid(), the navigator's current-page rule; 9c4b), and prints the twelve pages. Lines: "[ui-pages] " + the
	// dump of rust/crates/trs_input/src/pages_inventory.rs (dump_page); read-backs: "[ui-pages-readback] ".
	// NOT COMPILED OR RUN (9c4b, compile-only rule).
	[System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
	private static void RunPagesProbe(string path)
	{
		// The pages need Main.Assets (NewCraftingUI and its panels), which exists only after Game.Run has initialised the game:
		// the run happens in DrawProbeGame.Draw through the hook (run C, 2026-12-17). Draw exits the process when it is done.
		DrawProbeGame.PagesHook = () => RunPages(path);
		using (var game = new DrawProbeGame())
		{
			game.Run();
		}
	}

	// The same ids as pages_inventory.rs SCRIPT_PAGE_IDS.
	// The twelve pages of 9c4a-9c4b, the thirteen of 9c5 and the six menu pages of 9c6 (1000-1005; the Rust side is SCRIPT_PAGE_IDS, id order).
	private static readonly int[] PageIds = { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 1000, 1001, 1002, 1003, 1004, 1005 };

	private static void RunPages(string path)
	{
		Terraria.Main.UIScale = 1f;
		Terraria.Main.gameMenu = true;
		Terraria.Main.myPlayer = 0;
		Terraria.Main.player[0] = new Player();
		PlayerInput.Triggers.Initialize();
		PlayerInput.MouseX = 0;
		PlayerInput.MouseY = 0;
		PlayerInput.NavigatorRebindingLock = 0;

		var rows = new List<PageRow>();
		foreach (string raw in File.ReadAllLines(path))
		{
			string line = raw.Trim();
			if (line.Length == 0 || line.StartsWith("#", StringComparison.Ordinal)) continue;
			string[] f = line.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
			if (f[0] == "header") continue;
			var row = new PageRow { Init = f[0] == "init", Name = f.Length > 1 && f[0] == "state" ? f[1] : "init", Values = new Dictionary<string, string>() };
			for (int i = 2; i < f.Length; i++)
			{
				string[] kv = f[i].Split(new[] { '=' }, 2);
				row.Values[kv[0]] = kv[1];
			}
			rows.Add(row);
		}

		// The probe does not run Main.Initialize, so the two objects vanilla's Main constructor creates (Main.cs 10805-10806:
		// _achievements, _achievementAdvisor) are created here the same way; without the advisor, Main.HasSpaceForControllerAchievementAdvisor
		// throws a NullReferenceException (run C, 2026-12-17).
		FieldInfo achievementsField = typeof(Terraria.Main).GetField("_achievements", BindingFlags.Instance | BindingFlags.NonPublic);
		FieldInfo advisorField = typeof(Terraria.Main).GetField("_achievementAdvisor", BindingFlags.Instance | BindingFlags.NonPublic);
		achievementsField.SetValue(Terraria.Main.instance, new AchievementManager());
		advisorField.SetValue(Terraria.Main.instance, new Terraria.UI.AchievementAdvisor());
		// Probe run C3: the advisor's cards are made as vanilla does (PostContentLoadInitialize, Main.cs 11030-11031): the
		// achievements are registered (AchievementInitializer.Load), then AchievementAdvisor.Initialize builds the cards. The
		// card list is kept as the start list; the advisor key restores it (1) or clears it (0), see SetAdvisorCards.
		AchievementInitializer.Load();
		Terraria.Main.AchievementAdvisor.Initialize();
		advisorCardsStart = new List<object>();
		foreach (object card in (System.Collections.IList)AdvisorCardsField().GetValue(Terraria.Main.AchievementAdvisor)) advisorCardsStart.Add(card);
		// The fonts (vanilla's AssetInitializer.LoadFonts, by reflection as UiLayoutProbe.cs does): NewCraftingUI's UIText needs them.
		typeof(AssetInitializer).GetMethod("LoadFonts", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { (ReLogic.Content.AssetRequestMode)1 });
		// PlayerInput.Initialize (as InputProbe.cs does: the profiles are the presets, the save folder is the scratch one, so no
		// real profile file is read). Without it CurrentProfile is null and the page Enter handlers (LockGamepadButtons) throw (run C).
		PlayerInput.Initialize();
		// Load() is vanilla's; it runs at the base state (the rows are applied after it, as the Rust side does).
		ResetBase();
		UILinksInitializer.Load();

		foreach (PageRow row in rows)
		{
			if (row.Init)
			{
				Console.WriteLine("[ui-pages] init");
			}
			else
			{
				ResetBase();
				ApplyState(row.Values);
				foreach (int id in PageIds)
				{
					// The navigator updates only its current page, which is valid: an invalid page is not updated (9c4b).
					if (UILinkPointNavigator.Pages[id].IsValid())
					{
						UILinkPointNavigator.Pages[id].Update();
					}
				}
				Console.WriteLine("[ui-pages] state " + row.Name);
				Console.WriteLine("[ui-pages-readback] state=" + row.Name + ReadBack());
			}
			foreach (int id in PageIds)
			{
				DumpPage(id);
			}
		}
	}

	private sealed class PageRow
	{
		public bool Init;
		public string Name;
		public Dictionary<string, string> Values;
	}

	// The base values of the rows (the same as pages_inventory.rs reset_base). Values the probe cannot set through a
	// public member are listed at their vanilla start value and read back; a mismatch shows in the read-back line.
	private static void ResetBase()
	{
		// The in-world state: vanilla's master-mode accessory slot is shown while Main.gameMenu is on (Player.cs 12668-12691),
		// so the menu flag is off in the base and only the menu rows set it (game_menu). RunPages set it on before (run C).
		Terraria.Main.gameMenu = false;
		SetExtraSlots(0);
		SetTile("none");
		Terraria.Main.LocalPlayer.chest = -1;
		SetStatic(typeof(Terraria.Main), "npcShop", 0);
		Terraria.Main.InReforgeMenu = false;
		SetCreativeEnabled(false);
		SetBannersAvailable(false);
		SetHairstyleCount(-1);
		// Probe run C2: the crafting grid setting (Player.Settings.CraftingGridControl, Player.cs 363) starts Modern.
		Terraria.Player.Settings.CraftingGridControl = Terraria.Player.Settings.CraftingGridMode.Modern;
		Terraria.Main.GameMode = 0; // a no-op with no world file (GameMode setter); the read-back shows it
		Terraria.Main.netMode = 0;
		Terraria.Main.teamBasedSpawnsSeed = false;
		SetStatic(typeof(Terraria.Main), "_settingsButtonIsPushedToSide", false);
		Terraria.Main.EquipPage = 0;
		UILinkPointNavigator.Shortcuts.BUILDERACCCOUNT = 0;
		UILinkPointNavigator.Shortcuts.INFOACCCOUNT = 0;
		UILinkPointNavigator.Shortcuts.BUFFS_DRAWN = 0;
		UILinkPointNavigator.Shortcuts.BUFFS_PER_COLUMN = 0;
		UILinkPointNavigator.Shortcuts.NPCS_IconsTotal = 0;
		UILinkPointNavigator.Shortcuts.NPCS_IconsPerColumn = 100;
		UILinkPointNavigator.OverridePoint = -1;
		UILinkPointNavigator.OldPage = 1000;
		// 9c5: the windows and the crafting, banner and housing values (their start values as the game sets them).
		Terraria.Main.hairWindow = false;
		Terraria.Main.clothesWindow = false;
		Terraria.Main.InGuideCraftMenu = false;
		Terraria.Main.PipsUseGrid = false;
		Terraria.Main.numAvailableRecipes = 0;
		Terraria.Main.focusRecipe = 0;
		Terraria.Main.hairStart = 0;
		Terraria.Main.selClothes = 0;
		UILinkPointNavigator.Shortcuts.CRAFT_CurrentIngredientsCount = 0;
		UILinkPointNavigator.Shortcuts.CRAFT_IconsPerRow = 100;
		UILinkPointNavigator.Shortcuts.CRAFT_IconsPerColumn = 100;
		UILinkPointNavigator.Shortcuts.NPCS_HoveredBanner = -2;
		UILinkPointNavigator.Shortcuts.NPCS_SelectedNPC = -2;
		// Closing an open crafting UI from the previous row sets Main.playerInventory = false (NewCraftingUI.Close, cs 874),
		// so the base value is set after it (run C3: the shop row read 0 in vanilla from this, not from the shop).
		// Probe run C4: the close runs NewCraftingUI.OnDeactivate (cs 919-923: ChangePoint(1500)), which enters page 9, sets its
		// point and the navigator's OldPage and OverridePoint. The rows carry only their own keys (the Rust side has no close),
		// so those effects are undone here: page 9's point, the navigator statics (the base above) and PipsUseGrid (the base).
		int keptPoint9 = UILinkPointNavigator.Pages.ContainsKey(9) ? UILinkPointNavigator.Pages[9].CurrentPoint : -1; // registered by Load()
		CloseNewCrafting();
		if (keptPoint9 != -1) UILinkPointNavigator.Pages[9].CurrentPoint = keptPoint9;
		UILinkPointNavigator.OverridePoint = -1;
		UILinkPointNavigator.OldPage = 1000;
		Terraria.Main.PipsUseGrid = false;
		Terraria.Main.playerInventory = true;
		// Probe run C3: the menu rows' values leaked into later rows (talkNPC into options_left, the options window into
		// creative_menu). The start values (Main.cs, UILinkPointNavigator.cs 22-28, IngameOptions.category 0) are set here.
		SetMember(Terraria.Main.LocalPlayer, "talkNPC", -1);
		Terraria.Main.LocalPlayer.sign = -1;
		Terraria.Main.ingameOptionsWindow = false;
		IngameOptions.category = 0;
		UILinkPointNavigator.CurrentPage = 0;
		Terraria.Main.inputTextEscape = false;
		Terraria.Main.npcChatRelease = false;
		Terraria.Main.mouseLeftRelease = false;
		UILinkPointNavigator.Shortcuts.NPCCHAT_ButtonsNew = false;
		UILinkPointNavigator.Shortcuts.NPCCHAT_ButtonsCount = 1;
		UILinkPointNavigator.Shortcuts.NPCCHAT_ButtonsRight = false;
		UILinkPointNavigator.Shortcuts.NPCCHAT_ButtonsRight2 = false;
		UILinkPointNavigator.Shortcuts.INGAMEOPTIONS_BUTTONS_LEFT = 0;
		UILinkPointNavigator.Shortcuts.INGAMEOPTIONS_BUTTONS_RIGHT = 0;
		UILinkPointNavigator.Shortcuts.OPTIONS_BUTTON_SPECIALFEATURE = 0;
		// Probe run C3: the pip page starts at Recipes (Main.cs 1796), so InPipBanner is false (Main.cs 2941-2950).
		Terraria.Main.PipsCurrentPage = Terraria.Main.PipPage.Recipes;
		SetAdvisorCards(false);
	}

	private static void ApplyState(Dictionary<string, string> v)
	{
		foreach (KeyValuePair<string, string> kv in v)
		{
			// Not every value is a number (tile=doll|rack|other, a computed key that is skipped below): such a value is 0 here.
			int n = int.TryParse(kv.Value, NumberStyles.Integer, CultureInfo.InvariantCulture, out int parsed) ? parsed : 0;
			switch (kv.Key)
			{
				case "chest": Terraria.Main.LocalPlayer.chest = n; break;
				case "npc_shop": SetStatic(typeof(Terraria.Main), "npcShop", n); break;
				case "reforge": Terraria.Main.InReforgeMenu = n != 0; break;
				case "new_crafting": if (n != 0) OpenNewCrafting(); else CloseNewCrafting(); break;
				case "journey": Terraria.Main.GameMode = n != 0 ? 3 : 0; break;
				case "creative_enabled": SetCreativeEnabled(n != 0); break;
				// creative_blocked and extra are computed by vanilla (CreativeUI.Blocked, GetAmountOfExtraAccessorySlotsToShow):
				// the probe reaches them through the game's own state (talkNPC, the chest, the tile anchor, the armour slots, the
				// menu flag); the read-back shows the value vanilla holds. in_pip and advisor are set (run C3, see SetAdvisorCards).
				case "extra": SetExtraSlots(n); break;
				case "tile": SetTile(kv.Value); break;
				case "creative_blocked": break;
				// Probe run C3: the pip page (Main.PipsCurrentPage, public): 1 is the banner page (InPipBanner, Main.cs 2941-2950).
				case "in_pip": Terraria.Main.PipsCurrentPage = n != 0 ? Terraria.Main.PipPage.Banners : Terraria.Main.PipPage.Recipes; break;
				case "advisor": SetAdvisorCards(n != 0); break;
				// 9c5: set through the game's fields; chest_ui (Main.ChestOrShopUIVisible), in_pip_crafting (Main.InPipCrafting),
				// banners (BannerClaimingUI.AnyAvailableBanners), hair_styles (the unlocked hairstyles) and rec_start
				// (CraftingUI.recStart) are computed by vanilla: the read-back shows the value (no setter here).
				case "banners": SetBannersAvailable(n != 0); break;
				case "hair_styles": SetHairstyleCount(n); break;
				case "craft_classic": Terraria.Player.Settings.CraftingGridControl = n != 0 ? Terraria.Player.Settings.CraftingGridMode.Classic : Terraria.Player.Settings.CraftingGridMode.Modern; break;
				case "chest_ui": case "in_pip_crafting": case "rec_start": break;
				case "hair": Terraria.Main.hairWindow = n != 0; break;
				case "clothes": Terraria.Main.clothesWindow = n != 0; break;
				case "in_guide": Terraria.Main.InGuideCraftMenu = n != 0; break;
				case "ingredients": UILinkPointNavigator.Shortcuts.CRAFT_CurrentIngredientsCount = n; break;
				case "craft_row": UILinkPointNavigator.Shortcuts.CRAFT_IconsPerRow = n; break;
				case "craft_column": UILinkPointNavigator.Shortcuts.CRAFT_IconsPerColumn = n; break;
				case "recipes": Terraria.Main.numAvailableRecipes = n; break;
				case "focus": Terraria.Main.focusRecipe = n; break;
				case "hair_start": Terraria.Main.hairStart = n; break;
				case "pips_grid": Terraria.Main.PipsUseGrid = n != 0; break;
				case "reforge_item": Terraria.Main.reforgeItem.type = n; break;
				case "mouse_stack": Terraria.Main.mouseItem.stack = n; break;
				case "npc_hovered": UILinkPointNavigator.Shortcuts.NPCS_HoveredBanner = n; break;
				case "npc_selected": UILinkPointNavigator.Shortcuts.NPCS_SelectedNPC = n; break;
				case "sel_clothes": Terraria.Main.selClothes = n; break;
				case "settings_side": SetStatic(typeof(Terraria.Main), "_settingsButtonIsPushedToSide", n != 0); break;
				case "pvp": Terraria.Main.netMode = n != 0 ? 1 : 0; break;
				case "team": Terraria.Main.teamBasedSpawnsSeed = n != 0; break;
				case "equip_page": Terraria.Main.EquipPage = n; break;
				case "player_inventory": Terraria.Main.playerInventory = n != 0; break;
				case "builder": UILinkPointNavigator.Shortcuts.BUILDERACCCOUNT = n; break;
				case "info": UILinkPointNavigator.Shortcuts.INFOACCCOUNT = n; break;
				case "buffs_drawn": UILinkPointNavigator.Shortcuts.BUFFS_DRAWN = n; break;
				case "buffs_per_column": UILinkPointNavigator.Shortcuts.BUFFS_PER_COLUMN = n; break;
				case "npcs_total": UILinkPointNavigator.Shortcuts.NPCS_IconsTotal = n; break;
				case "npcs_per_column": UILinkPointNavigator.Shortcuts.NPCS_IconsPerColumn = n; break;
				// 9c6 (the menu pages). Settable: the Main and navigator statics, IngameOptions.category, the local player's
				// talkNPC (private setter, reflection) and sign, and the Shortcuts of the NPC chat and the options.
				case "talk": SetMember(Terraria.Main.LocalPlayer, "talkNPC", n); break;
				case "sign": Terraria.Main.LocalPlayer.sign = n; break;
				case "game_menu": Terraria.Main.gameMenu = n != 0; break;
				case "ingame_options": Terraria.Main.ingameOptionsWindow = n != 0; break;
				case "current_page": UILinkPointNavigator.CurrentPage = n; break;
				case "category": IngameOptions.category = n; break;
				case "escape": Terraria.Main.inputTextEscape = n != 0; break;
				case "npc_chat_release": Terraria.Main.npcChatRelease = n != 0; break;
				case "mouse_left_release": Terraria.Main.mouseLeftRelease = n != 0; break;
				case "override": UILinkPointNavigator.OverridePoint = n; break;
				case "npc_buttons_new": UILinkPointNavigator.Shortcuts.NPCCHAT_ButtonsNew = n != 0; break;
				case "npc_buttons_count": UILinkPointNavigator.Shortcuts.NPCCHAT_ButtonsCount = n; break;
				case "npc_buttons_right": UILinkPointNavigator.Shortcuts.NPCCHAT_ButtonsRight = n != 0; break;
				case "npc_buttons_right2": UILinkPointNavigator.Shortcuts.NPCCHAT_ButtonsRight2 = n != 0; break;
				case "options_left": UILinkPointNavigator.Shortcuts.INGAMEOPTIONS_BUTTONS_LEFT = n; break;
				case "options_right": UILinkPointNavigator.Shortcuts.INGAMEOPTIONS_BUTTONS_RIGHT = n; break;
				case "options_special": UILinkPointNavigator.Shortcuts.OPTIONS_BUTTON_SPECIALFEATURE = n; break;
				// Read-back only (computed by the game; the Rust side takes them from its own facts): the menu and in-game UI
				// visibility, social invites, the bestiary state.
				case "menu_ui": case "in_game_ui": case "social_invite": case "bestiary": break;
				default: throw new InvalidOperationException("unknown state key " + kv.Key);
			}
		}
	}

	// The extra accessory slots (Player.GetAmountOfExtraAccessorySlotsToShow, Player.cs 4279-4291): the demon heart slot is
	// shown when armor[8] has an item type (CanDemonHeartAccessoryBeShown, Player.cs 4261-4268) and the master mode slot when
	// armor[9] has one (Player.cs 4270-4277). Without a world file the difficulty is Classic, so the flags cannot do it (run C).
	private static void SetExtraSlots(int n)
	{
		Terraria.Main.LocalPlayer.armor[8].type = n >= 1 ? 1 : 0;
		Terraria.Main.LocalPlayer.armor[9].type = n >= 2 ? 1 : 0;
	}

	// The tile entity the local player uses (Player.tileEntityAnchor, PlayerInteractionAnchor.GetTileEntity: the entity with
	// the anchor's id in TileEntity.ByID): none clears the anchor; doll and rack register a TEDisplayDoll or TEHatRack under a
	// probe id (7001, not used by a world) and point the anchor at it (run C).
	private const int ProbeTileEntityId = 7001;

	private static void SetTile(string v)
	{
		Terraria.DataStructures.TileEntity.ByID.Remove(ProbeTileEntityId);
		if (v == "none")
		{
			Terraria.Main.LocalPlayer.tileEntityAnchor.Clear();
			return;
		}
		Terraria.DataStructures.TileEntity te;
		if (v == "doll") te = new Terraria.GameContent.Tile_Entities.TEDisplayDoll();
		else if (v == "rack") te = new Terraria.GameContent.Tile_Entities.TEHatRack();
		else throw new InvalidOperationException("unknown tile value " + v);
		te.ID = ProbeTileEntityId;
		Terraria.DataStructures.TileEntity.ByID[ProbeTileEntityId] = te;
		Terraria.Main.LocalPlayer.tileEntityAnchor.Set(ProbeTileEntityId, 0, 0);
	}

	// Sets a field or a property (also one with a private setter) of an object by name.
	private static void SetMember(object target, string name, object value)
	{
		var type = target.GetType();
		var field = type.GetField(name, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic);
		if (field != null) { field.SetValue(target, value); return; }
		var property = type.GetProperty(name, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic);
		property.GetSetMethod(true).Invoke(target, new[] { value });
	}

	private static string ReadBack()
	{
		return " chest=" + Terraria.Main.LocalPlayer.chest
			+ " npc_shop=" + Terraria.Main.npcShop
			+ " reforge=" + (Terraria.Main.InReforgeMenu ? 1 : 0)
			+ " new_crafting=" + (NewCraftingUI.Visible ? 1 : 0)
			+ " journey=" + (Terraria.Main.IsJourneyMode ? 1 : 0)
			+ " creative_blocked=" + (Terraria.Main.CreativeMenu.Blocked ? 1 : 0)
			+ " creative_enabled=" + (Terraria.Main.CreativeMenu.Enabled ? 1 : 0)
			+ " in_pip=" + (Terraria.Main.InPipBanner ? 1 : 0)
			+ " settings_side=" + (Terraria.Main.IsSettingsButtonPushedToSide() ? 1 : 0)
			+ " pvp=" + (Terraria.Main.ShouldPVPDraw ? 1 : 0)
			+ " team=" + (Terraria.Main.ShouldTeamSelectDraw ? 1 : 0)
			+ " extra=" + Terraria.Main.player[Terraria.Main.myPlayer].GetAmountOfExtraAccessorySlotsToShow()
			+ " advisor=" + (Terraria.Main.HasSpaceForControllerAchievementAdvisor ? 1 : 0)
			+ " equip_page=" + Terraria.Main.EquipPage
			+ " player_inventory=" + (Terraria.Main.playerInventory ? 1 : 0)
			+ " builder=" + UILinkPointNavigator.Shortcuts.BUILDERACCCOUNT
			+ " info=" + UILinkPointNavigator.Shortcuts.INFOACCCOUNT
			+ " buffs_drawn=" + UILinkPointNavigator.Shortcuts.BUFFS_DRAWN
			+ " buffs_per_column=" + UILinkPointNavigator.Shortcuts.BUFFS_PER_COLUMN
			+ " npcs_total=" + UILinkPointNavigator.Shortcuts.NPCS_IconsTotal
			+ " npcs_per_column=" + UILinkPointNavigator.Shortcuts.NPCS_IconsPerColumn;
	}

	// One page as pages_inventory.rs dump_page prints it (the page's valid flag is IsValid()).
	private static void DumpPage(int id)
	{
		UILinkPage page = UILinkPointNavigator.Pages[id];
		Console.WriteLine("[ui-pages] page=" + id
			+ " default=" + page.DefaultPoint
			+ " current=" + page.CurrentPoint
			+ " left=" + page.PageOnLeft
			+ " right=" + page.PageOnRight
			+ " valid=" + (page.IsValid() ? 1 : 0));
		foreach (KeyValuePair<int, UILinkPoint> kv in page.LinkMap)
		{
			UILinkPoint p = kv.Value;
			Console.WriteLine("[ui-pages] point=" + kv.Key
				+ " enabled=" + (p.Enabled ? 1 : 0)
				+ " left=" + p.Left
				+ " right=" + p.Right
				+ " up=" + p.Up
				+ " down=" + p.Down
				+ " pos=" + p.Position.X.ToString(CultureInfo.InvariantCulture) + "," + p.Position.Y.ToString(CultureInfo.InvariantCulture));
		}
	}

	// Probe run C2: `hair_styles=N` is the unlocked list of Main.Hairstyles (the public AvailableHairstyles, read by the hair
	// pages, UILinksInitializer.cs 1397 and 1439 use its Count): styles 0..N-1. N < 0 restores the start list, which is copied
	// the first time (the game's own RebuildList state before any row).
	private static List<int> hairstyleStart;

	private static void SetHairstyleCount(int n)
	{
		List<int> list = Terraria.Main.Hairstyles.AvailableHairstyles;
		if (hairstyleStart == null) hairstyleStart = new List<int>(list);
		list.Clear();
		if (n < 0) list.AddRange(hairstyleStart);
		else for (int i = 0; i < n; i++) list.Add(i);
	}

	// Probe run C3: the advisor key. HasSpaceForControllerAchievementAdvisor needs a card that is achievable and not completed
	// (AchievementAdvisor.HasAvailableCardToDisplay, AchievementAdvisor.cs 185-196): the cards of Initialize are the start list;
	// 1 puts them back, 0 empties the list (no card, the same result as every card completed).
	private static List<object> advisorCardsStart;

	private static FieldInfo AdvisorCardsField()
	{
		return typeof(Terraria.UI.AchievementAdvisor).GetField("_cards", BindingFlags.NonPublic | BindingFlags.Instance);
	}

	private static void SetAdvisorCards(bool on)
	{
		System.Collections.IList list = (System.Collections.IList)AdvisorCardsField().GetValue(Terraria.Main.AchievementAdvisor);
		list.Clear();
		if (on) foreach (object card in advisorCardsStart) list.Add(card);
	}

	// Probe run C2: `banners` is the claimable banner counts of BannerSystem (private static claimableBanners, the state that
	// BannerClaimingUI.UpdateAndGetClaimableItemsCount reads, BannerSystem.cs 128 and BannerClaimingUI.cs 200-226). One
	// claimable banner (index 1) when on; then vanilla's own private update sets AnyAvailableBanners, as one tick does.
	private static void SetBannersAvailable(bool on)
	{
		FieldInfo counts = typeof(Terraria.GameContent.BannerSystem).GetField("claimableBanners", BindingFlags.NonPublic | BindingFlags.Static);
		ushort[] values = (ushort[])counts.GetValue(null);
		System.Array.Clear(values, 0, values.Length);
		if (on) values[1] = 1;
		MethodInfo update = typeof(Terraria.UI.BannerClaimingUI).GetMethod("UpdateAndGetClaimableItemsCount", BindingFlags.NonPublic | BindingFlags.Instance);
		update.Invoke(Terraria.Main.bannerUI, null);
	}

	private static void SetStatic(Type type, string name, object value)
	{
		FieldInfo field = type.GetField(name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static);
		if (field != null)
		{
			field.SetValue(null, value);
			return;
		}
		PropertyInfo property = type.GetProperty(name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static);
		if (property == null) throw new MissingMemberException(type.Name, name);
		property.GetSetMethod(true).Invoke(null, new[] { value });
	}

	private static void SetCreativeEnabled(bool on)
	{
		PropertyInfo property = typeof(CreativeUI).GetProperty("Enabled", BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
		property.GetSetMethod(true).Invoke(Terraria.Main.CreativeMenu, new object[] { on });
	}

	// NewCraftingUI.Visible is "CurrentState != null": Open and Close are the game's own (quiet, no sound).
	private static void OpenNewCrafting()
	{
		if (!NewCraftingUI.Visible) NewCraftingUI.Open(true);
	}

	private static void CloseNewCrafting()
	{
		if (NewCraftingUI.Visible) NewCraftingUI.Close(true);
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
