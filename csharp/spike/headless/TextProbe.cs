// plan 71, probe pass E1 (2026-12-17): the vanilla text dumps. Three groups, one run:
//   (a) PlayerInput.ComposeInstructionsForGamepad for the fifteen gamepad hint states of plan 71's 9a6 status (the Rust
//       tests state_01..state_15 in rust/crates/trs_input/src/instructions.rs). Line: "[ins-compose] state_NN <text>".
//   (b) ItemSlot.GetGamepadInstructions(Item[], context, slot) for the thirty fixtures of plan 71's 9c3b status (the Rust
//       tests fixture_01..fixture_30 in rust/crates/trs_input/src/item_slot_instructions.rs). Lines: "[ins-slot]
//       fixture_NN <text>", "[ins-slot-locks] fixture_NN <locked binding values, comma separated>", "[ins-slot-state]
//       fixture_NN slot=<type>:<stack> mouse=<type>:<stack> mode=<cursor mode>".
//   (c) the instruction text of every valid page after each row of ui_link_pages_script.tsv (the page rows of 9c4a2-9c6):
//       "[ins-page] state=<name> page=<id> early=<page text> point=<current point>:<point text> late=<page late text>";
//       invalid pages print "[ins-page] state=<name> page=<id> invalid".
//
// Setup and the page rows reuse UiLinkProbeProgram (its private ResetBase and ApplyState, by reflection, as the page
// probe runs them). The item predicates are real items (SetDefaults) with the flags the Rust fixtures set (equippable =
// headSlot 0, accessory, dye, prefix-able weapon); OpenableBag and HasItemSwap are set on one item type for one fixture
// and restored after it. Bindings: the UI profile's six trigger names are bound to themselves (as the Rust test kc()), and
// the Redigit gamepad profile is used for (a). Run: DrawProbeGame, the PagesHook path (no other env dump is set).
// Env: TEXT_PAGES_SCRIPT=<ui_link_pages_script.tsv> (the page rows).
// NOT COMPILED OR RUN BY THIS FILE'S WRITER: build with tools/build-text-probe.sh, run in a scratch folder (plan 71 9e/E1).
// Line prefixes: "[ins-compose] ", "[ins-slot] ", "[ins-slot-locks] ", "[ins-slot-state] ", "[ins-page] ".
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Achievements;
using Terraria.GameContent.UI;
using Terraria.GameInput;
using Terraria.ID;
using Terraria.Localization;
using Terraria.GameContent.UI.Chat;
using Terraria.Initializers;
using Terraria.UI;
using Terraria.UI.Gamepad;

namespace Terraria.PortDiag;

public static class TextProbeProgram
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
		Launch();
	}

	// Kept out of Main: the JIT of Main must not load DrawProbeGame (a Terraria.Main subclass, ReLogic) before the resolver
	// above is set (the same split as UiLinkProbeProgram.RunPagesProbe).
	[System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
	private static void Launch()
	{
		DrawProbeGame.PagesHook = () => Run();
		using (var game = new DrawProbeGame())
		{
			game.Run();
		}
	}

	private const BindingFlags AnyStatic = BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic;
	private const BindingFlags AnyInstance = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;

	private static void SetPrivate(Type type, string field, object value)
	{
		FieldInfo f = type.GetField(field, AnyStatic) ?? throw new InvalidOperationException("no field " + field);
		f.SetValue(null, value);
	}

	private static object CallUi(string method, params object[] args)
	{
		MethodInfo m = typeof(UiLinkProbeProgram).GetMethod(method, AnyStatic) ?? throw new InvalidOperationException("no method " + method);
		return m.Invoke(null, args);
	}

	private static readonly int[] PageIds = { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 1000, 1001, 1002, 1003, 1004, 1005 };

	// Start values kept at setup: the Redigit gamepad QuickBuff list, the pan control mode, and the UI profile's six
	// trigger bindings (restored after group (b)).
	private static List<string> quickBuffStart;
	private static ButtonControlMode panStart;
	private static readonly string[] Names = { "MouseLeft", "MouseRight", "Grapple", "SmartCursor", "SmartSelect", "QuickMount" };
	private static Dictionary<string, List<string>> uiBindingsStart = new Dictionary<string, List<string>>();

	private static void Run()
	{
		Setup();
		Compose();
		Slots();
		Pages();
		Console.WriteLine("[text-probe] done");
	}

	// The page probe's setup (UiLinkProbe.cs RunPages, without its row loop), so the navigator, the pages and the
	// profiles are those of a game that has loaded. The advisor's start cards are kept for ApplyState (the page probe does this
	// in RunPages).
	private static void Setup()
	{
		Terraria.Main.UIScale = 1f;
		Terraria.Main.gameMenu = true;
		Terraria.Main.myPlayer = 0;
		Terraria.Main.player[0] = new Player();
		// The game's player array is full (Main's constructor makes all 255); AnyoneToSpectate reads every slot (Player.cs 17276).
		for (int i = 1; i < Terraria.Main.player.Length; i++)
		{
			if (Terraria.Main.player[i] == null) Terraria.Main.player[i] = new Player();
			Terraria.Main.player[i].whoAmI = i;
		}
		PlayerInput.Triggers.Initialize();
		PlayerInput.MouseX = 0;
		PlayerInput.MouseY = 0;
		PlayerInput.NavigatorRebindingLock = 0;
		FieldInfo achievementsField = typeof(Main).GetField("_achievements", AnyInstance);
		FieldInfo advisorField = typeof(Main).GetField("_achievementAdvisor", AnyInstance);
		achievementsField.SetValue(Terraria.Main.instance, new AchievementManager());
		advisorField.SetValue(Terraria.Main.instance, new Terraria.UI.AchievementAdvisor());
		AchievementInitializer.Load();
		Terraria.Main.AchievementAdvisor.Initialize();
		List<object> cards = new List<object>();
		foreach (object card in (System.Collections.IList)typeof(Terraria.UI.AchievementAdvisor).GetField("_cards", AnyInstance).GetValue(Terraria.Main.AchievementAdvisor)) cards.Add(card);
		typeof(UiLinkProbeProgram).GetField("advisorCardsStart", AnyStatic).SetValue(null, cards);
		typeof(AssetInitializer).GetMethod("LoadFonts", AnyStatic).Invoke(null, new object[] { (ReLogic.Content.AssetRequestMode)1 });
		// Lang.misc, Lang.inter and Lang.menu are filled by the legacy localization (vanilla Program.cs 228, LangProbe.cs 149).
		// The English JSON (vanilla's loader, as LangProbe.cs Run does: SetLanguage before the legacy table).
		LanguageManager.Instance.SetLanguage(GameCulture.DefaultCulture);
		Terraria.Lang.InitializeLegacyLocalization();
		// The projectile hook flags (Main.Initialize, Main.cs 6756-6768: projHook for AI style 7) and the projectile slots.
		for (int i = 1; i < ProjectileID.Count; i++)
		{
			Projectile p = new Projectile();
			p.SetDefaults(i);
			if (p.hostile) Terraria.Main.projHostile[i] = true;
			if (p.aiStyle == 7) Terraria.Main.projHook[i] = true;
		}
		for (int i = 0; i < Terraria.Main.projectile.Length; i++)
		{
			if (Terraria.Main.projectile[i] == null) Terraria.Main.projectile[i] = new Projectile();
		}
		// Recipes (Main.Initialize, Main.cs 6783) and the chest slots the rows read (chest=3, the 9c5 rows).
		// The quick-craft text reads only the recipe's createItem (ItemSlot.GetQuickCraftGamepadInstructions: ItemSpace of
		// createItem). The full recipe list needs more of Main.Initialize than this probe runs (SetupRecipeGroups and SetupRecipes
		// throw here), so recipe 0 is one stub recipe with a copper shortsword as its output (availableRecipe[0] = 0).
		Terraria.Main.recipe[0] = new Recipe();
		Terraria.Main.recipe[0].createItem = MkItem(ItemID.CopperShortsword, 1, 1);
		for (int i = 0; i < 8; i++)
		{
			if (Terraria.Main.chest[i] == null)
			{
				// Chest has no public parameterless constructor (Chest.cs); its item slots are made here.
				Chest c = (Chest)System.Runtime.Serialization.FormatterServices.GetUninitializedObject(typeof(Chest));
				c.item = new Item[40];
				for (int k = 0; k < c.item.Length; k++) c.item[k] = new Item();
				Terraria.Main.chest[i] = c;
			}
		}
		// Main.item is filled by the world load in vanilla; the drop rows of the fixtures spawn an item (NewItem), so the slots exist.
		for (int i = 0; i < Terraria.Main.item.Length; i++)
		{
			if (Terraria.Main.item[i] == null) Terraria.Main.item[i] = new WorldItem();
		}
		PlayerInput.Initialize();
		CallUi("ResetBase");
		UILinksInitializer.Load();

		PlayerInputProfile prof = PlayerInput.CurrentProfile;
		quickBuffStart = new List<string>(prof.InputModes[InputMode.XBoxGamepad].KeyStatus["QuickBuff"]);
		panStart = prof.PanControl_Gamepad;
		foreach (string name in Names)
		{
			uiBindingsStart[name] = new List<string>(prof.InputModes[InputMode.XBoxGamepadUI].KeyStatus[name]);
		}
	}

	// The player and input state of groups (a) and (b): the Redigit profile, the gamepad in use with Grapple and MouseRight
	// shared, not building, no menu, no map, no smart interact target, no wiring UI, the local player alive with 58 copper
	// shortswords in the inventory (no transfer space issue, no grapple hook), the mouse empty.
	private static void ResetGamepad()
	{
		Terraria.Main.gameMenu = false;
		Terraria.Main.mapFullscreen = false;
		Terraria.Main.netMode = 0;
		Terraria.Main.myPlayer = 0;
		Terraria.Main.player[0] = new Player();
		Terraria.Main.player[0].whoAmI = 0;
		Terraria.Main.player[0].active = true;
		for (int i = 1; i < 3; i++)
		{
			Terraria.Main.player[i] = new Player();
			Terraria.Main.player[i].whoAmI = i;
			Terraria.Main.player[i].active = false;
		}
		Player me = Terraria.Main.LocalPlayer;
		for (int i = 0; i < 58; i++) me.inventory[i] = MkItem(ItemID.CopperShortsword, 1, 1);
		me.dead = false;
		me.deadTime = 0;
		me.spectating = -1;
		me.team = 0;
		me.chest = -1;
		me.dye = new Item[10];
		for (int i = 0; i < 10; i++) me.dye[i] = new Item();
		me.miscDyes = new Item[5];
		for (int i = 0; i < 5; i++) me.miscDyes[i] = new Item();
		me.hideVisibleAccessory = new bool[10];
		for (int i = 0; i < 8; i++) me.hideMisc[i] = false;
		Terraria.Main.mouseItem = new Item();
		// UILinkPointNavigator.Available (cs 115-121): the inventory, options, clothes, talk, sign and menu UI all closed.
		Terraria.Main.playerInventory = false;
		Terraria.Main.ingameOptionsWindow = false;
		Terraria.Main.clothesWindow = false;
		SetMember(me, "talkNPC", -1);
		SetMember(me, "sign", -1);
		Terraria.Main.MenuUI.IsVisible = false;

		PlayerInput.CurrentInputMode = InputMode.XBoxGamepad;
		PlayerInput.GrappleAndInteractAreShared = true;
		SetPrivate(typeof(PlayerInput), "_InBuildingMode", false);
		PlayerInput.SetSelectedProfile("Redigit's Pick");
		PlayerInputProfile prof = PlayerInput.CurrentProfile;
		prof.InputModes[InputMode.XBoxGamepad].KeyStatus["QuickBuff"] = new List<string>(quickBuffStart);
		prof.PanControl_Gamepad = panStart;

		SetNavigatorAvailable(false);
		LockedButtons().Clear();
		Terraria.Main.SmartInteractX = -1;
		Terraria.Main.SmartInteractY = -1;
		Terraria.Main.SmartInteractNPC = -1;
		Terraria.Main.SmartInteractProj = -1;
		Terraria.Main.SmartInteractShowingGenuine = false;
		Terraria.Main.SmartInteractShowingFake = false;
		Terraria.Main.HasInteractableObjectThatIsNotATile = false;
		SetWiresOpen(false);
	}

	// A property or field by name, with a private setter allowed (as UiLinkProbe.cs SetMember does for talkNPC).
	private static void SetMember(object target, string name, object value)
	{
		PropertyInfo p = target.GetType().GetProperty(name, AnyInstance);
		if (p != null && p.CanWrite) { p.SetValue(target, value); return; }
		if (p != null) { p.GetSetMethod(true).Invoke(target, new[] { value }); return; }
		target.GetType().GetField(name, AnyInstance).SetValue(target, value);
	}

	private static void SetWiresOpen(bool open)
	{
		FieldInfo radial = typeof(WiresUI).GetField("radial", AnyStatic);
		object r = radial.GetValue(null);
		r.GetType().GetField("active", AnyInstance).SetValue(r, open);
	}

	private static Item MkItem(int type, int stack, int max)
	{
		Item it = new Item();
		it.SetDefaults(type);
		it.stack = stack;
		it.maxStack = max;
		return it;
	}

	// An equippable item (CanBeEquipped through headSlot, Item.cs 1160-1175).
	private static Item Equip(int type, int stack = 1, int max = 1)
	{
		Item it = MkItem(type, stack, max);
		it.headSlot = 0;
		return it;
	}

	// (a) the fifteen gamepad hint states (instructions.rs state_01..state_15).
	private static void Compose()
	{
		for (int n = 1; n <= 15; n++)
		{
			ResetGamepad();
			ApplyComposeState(n);
			string text = PlayerInput.ComposeInstructionsForGamepad();
			Console.WriteLine("[ins-compose] state_" + n.ToString("00") + " " + text);
		}
	}

	private static void ApplyComposeState(int n)
	{
		Player me = Terraria.Main.LocalPlayer;
		if (n == 2 || n == 5) PlayerInput.GrappleAndInteractAreShared = false;
		if (n == 4 || n == 5)
		{
			me.inventory[me.selectedItem] = MkItem(ItemID.SniperRifle, 1, 1);
		}
		if (n == 2 || n == 3 || n == 5 || n == 4)
		{
			me.inventory[1] = MkItem(ItemID.AmethystHook, 1, 1);
		}
		if (n == 4 || n == 5)
		{
			PlayerInput.CurrentProfile.PanControl_Gamepad = ButtonControlMode.Hold;
		}
		if (n == 6 || n == 7) Terraria.Main.mapFullscreen = true;
		if (n == 7)
		{
			Terraria.Main.netMode = 1;
			me.inventory[2] = MkItem((short)2997, 1, 1);
		}
		if (n == 8) Terraria.Main.gameMenu = true;
		if (n == 9) SetNavigatorAvailable(true);
		if (n == 10) { me.dead = true; me.deadTime = 0; }
		if (n == 11)
		{
			me.dead = true;
			me.deadTime = 100000;
			Terraria.Main.player[1].active = true;
		}
		if (n == 12) me.spectating = 2;
		if (n == 13)
		{
			me.spectating = 2;
			me.team = 1;
			Terraria.Main.player[2].team = 1;
			Terraria.Main.player[2].active = true;
			me.inventory[3] = MkItem((short)2997, 1, 1);
			PlayerInput.CurrentProfile.InputModes[InputMode.XBoxGamepad].KeyStatus["QuickBuff"] = new List<string> { "A" };
		}
		if (n == 14) SetPrivate(typeof(PlayerInput), "_InBuildingMode", true);
		if (n == 15) SetWiresOpen(true);
	}

	// Available = not in the inventory, options, talk, sign, map, clothes, menu UI, and the in-game UI visible (cs 115-121).
	private static void SetNavigatorAvailable(bool on)
	{
		Terraria.Main.InGameUI.SetState(on ? new UIState() : null);
		Terraria.Main.InGameUI.IsVisible = on; // a plain field: SetState does not set it for null (UserInterface.cs 101, 302)
	}

	// (b) the thirty item slot fixtures. The six trigger names are bound to themselves in the UI profile (as the Rust kc()).
	private static void Slots()
	{
		PlayerInputProfile prof = PlayerInput.CurrentProfile;
		foreach (string name in Names)
		{
			prof.InputModes[InputMode.XBoxGamepadUI].KeyStatus[name] = new List<string> { name };
		}
		for (int n = 1; n <= 30; n++)
		{
			ResetGamepad();
			var pressed = new List<string>();
			Item[] arr = new Item[1];
			int context = 0;
			int slot = 0;
			Action restore = null;
			CallUi("SetBannersAvailable", false);
			Item[] single = new Item[] { new Item() };
			switch (n)
			{
				case 1: arr = single; context = 0; break;
				case 2: single[0] = Equip(ItemID.CopperShortsword); arr = single; context = 0; break;
				case 3: single[0] = Equip(ItemID.CopperShortsword); arr = single; context = 0; pressed.Add("Grapple"); break;
				case 4: single[0] = MkItem(ItemID.Torch, 5, 999); arr = single; context = 0; break;
				case 5: single[0] = MkItem(ItemID.Torch, 5, 999); Terraria.Main.mouseItem = MkItem(ItemID.Torch, 3, 999); arr = single; context = 0; break;
				case 6:
					single[0] = MkItem(ItemID.CopperShortsword, 1, 1);
					SetFlag(ItemID.CopperShortsword, "OpenableBag", true, ref restore);
					arr = single; context = 0; pressed.Add("Grapple"); break;
				case 7:
					single[0] = MkItem(ItemID.CopperShortsword, 1, 1);
					SetFlag(ItemID.CopperShortsword, "HasItemSwap", true, ref restore);
					arr = single; context = 0; break;
				case 8: Terraria.Main.mouseItem = MkItem(ItemID.Gel, 1, 1); arr = single; context = 0; pressed.Add("SmartSelect"); break;
				case 9: single[0] = Equip(ItemID.CopperShortsword); Terraria.Main.mouseItem = Equip(ItemID.CopperBroadsword); arr = single; context = 0; break;
				case 10: single[0] = Equip(ItemID.CopperShortsword); arr = single; context = 1; break;
				case 11: Terraria.Main.mouseItem = Equip(ItemID.CopperBroadsword); arr = single; context = 2; break;
				case 12: single[0] = Equip(ItemID.CopperBroadsword); arr = single; context = 4; break;
				case 13: single[0] = MkItem(ItemID.Torch, 5, 999); Terraria.Main.mouseItem = MkItem(ItemID.Torch, 3, 999); arr = single; context = 3; break;
				case 14: single[0] = MkItem(ItemID.Torch, 5, 999); arr = single; context = 32; break;
				case 15: single[0] = MkItem(ItemID.Torch, 1, 1); arr = single; context = 15; break;
				case 16: Terraria.Main.mouseItem = MkItem(ItemID.Gel, 1, 1); arr = single; context = 15; break;
				case 17: single[0] = MkItem(ItemID.Torch, 3, 9); Terraria.Main.mouseItem = MkItem(ItemID.Torch, 2, 9); arr = single; context = 15; break;
				case 18: single[0] = Equip(ItemID.CopperBroadsword); arr = single; context = 8; break;
				case 19:
					Terraria.Main.mouseItem = Equip(ItemID.CopperBroadsword);
					EmptyInventory();
					arr = single; context = 8; break;
				case 20: single[0] = Equip(ItemID.CopperShortsword); single[0].accessory = true; arr = single; context = 10; break;
				case 21:
					single[0] = Equip(ItemID.CopperShortsword); single[0].accessory = true;
					me().hideVisibleAccessory[0] = true;
					arr = single; context = 10; pressed.Add("Grapple"); break;
				case 22: arr = single; context = 17; pressed.Add("Grapple"); break;
				case 23:
					arr = new Item[] { new Item(), MkItem(ItemID.Torch, 1, 1) };
					me().hideMisc[1] = true;
					context = 19; slot = 1; break;
				case 24:
					me().dye[2] = MkItem(ItemID.Torch, 1, 1); me().dye[2].dye = 4;
					arr = me().dye; context = 12; slot = 2; break;
				case 25:
					me().miscDyes[1] = MkItem(ItemID.Torch, 1, 1); me().miscDyes[1].dye = 4;
					Terraria.Main.mouseItem = MkItem(ItemID.Torch, 1, 1); Terraria.Main.mouseItem.dye = 5;
					me().hideMisc[1] = true;
					arr = me().miscDyes; context = 12; slot = 1; break;
				case 26:
					single[0] = MkItem(ItemID.Torch, 1, 1); single[0].dye = 4;
					arr = single; context = 33; break;
				case 27: arr = single; context = 18; break;
				case 28: single[0] = MkItem(ItemID.CopperShortsword, 1, 1); Terraria.Main.mouseItem = MkItem(ItemID.Gel, 1, 1); arr = single; context = 6; break;
				case 29:
					single[0] = MkItem(ItemID.CopperShortsword, 1, 1);
					Terraria.Main.mouseItem = MkItem(ItemID.CopperBroadsword, 1, 1);
					EmptyInventory();
					arr = single; context = 5; break;
				case 30: CallUi("SetBannersAvailable", true); arr = single; context = 22; break;
			}
			foreach (string name in Names)
			{
				PlayerInput.Triggers.Current.KeyStatus[name] = false;
				PlayerInput.Triggers.Old.KeyStatus[name] = false;
				PlayerInput.Triggers.JustPressed.KeyStatus[name] = false;
				PlayerInput.Triggers.JustReleased.KeyStatus[name] = false;
			}
			foreach (string name in pressed)
			{
				PlayerInput.Triggers.Current.KeyStatus[name] = true;
				PlayerInput.Triggers.JustPressed.KeyStatus[name] = true;
			}
			string text = ItemSlot.GetGamepadInstructions(arr, context, slot);
			Console.WriteLine("[ins-slot] fixture_" + n.ToString("00") + " " + text);
			Console.WriteLine("[ins-slot-locks] fixture_" + n.ToString("00") + " " + string.Join(",", LockedButtons()));
			Item after = arr[slot];
			// The item kinds are "air" or "item" (the probe's item ids are not the Rust fixture types): the stack is the swap check.
			Console.WriteLine("[ins-slot-state] fixture_" + n.ToString("00") + " slot=" + Kind(after) + ":" + after.stack + " mouse=" + Kind(Terraria.Main.mouseItem) + ":" + Terraria.Main.mouseItem.stack + " mode=" + PlayerInput.SettingsForUI.CurrentCursorMode);
			restore?.Invoke();
		}
		foreach (string name in Names)
		{
			prof.InputModes[InputMode.XBoxGamepadUI].KeyStatus[name] = new List<string>(uiBindingsStart[name]);
		}
	}

	private static Player me() => Terraria.Main.LocalPlayer;

	// The inventory is emptied for the transfer rows (cs 4398-4404: CanTakeItemToPersonalInventory needs space).
	private static void EmptyInventory()
	{
		for (int i = 0; i < 58; i++) me().inventory[i] = new Item();
	}

	// Sets ItemID.Sets.OpenableBag or HasItemSwap for one type and returns the restore action through `restore`.
	private static void SetFlag(int type, string set, bool value, ref Action restore)
	{
		bool[] arr = (bool[])typeof(ItemID.Sets).GetField(set, AnyStatic).GetValue(null);
		bool old = arr[type];
		arr[type] = value;
		restore = () => arr[type] = old;
	}

	private static string Kind(Item it)
	{
		return it.type == 0 ? "air" : "item";
	}

	// The lock list of PlayerInput (LockGamepadButtons adds the binding values, cs 857-863).
	private static List<string> LockedButtons()
	{
		return (List<string>)typeof(PlayerInput).GetField("_buttonsLocked", AnyStatic).GetValue(null);
	}

	// (c) the page instruction texts (the rows of ui_link_pages_script.tsv, as UiLinkProbeProgram.RunPages runs them).
	private static void Pages()
	{
		string path = Environment.GetEnvironmentVariable("TEXT_PAGES_SCRIPT");
		if (string.IsNullOrEmpty(path)) throw new InvalidOperationException("TEXT_PAGES_SCRIPT must be set");
		foreach (string raw in File.ReadAllLines(path))
		{
			string line = raw.Trim();
			if (line.Length == 0 || line.StartsWith("#", StringComparison.Ordinal) || line.StartsWith("header", StringComparison.Ordinal)) continue;
			string[] f = line.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
			if (f[0] == "init")
			{
				Console.WriteLine("[ins-page] init");
				continue;
			}
			string name = f.Length > 1 && f[0] == "state" ? f[1] : "init";
			var values = new Dictionary<string, string>();
			for (int i = 2; i < f.Length; i++)
			{
				string[] kv = f[i].Split(new[] { '=' }, 2);
				values[kv[0]] = kv[1];
			}
			CallUi("ResetBase");
			CallUi("ApplyState", values);
			foreach (int id in PageIds)
			{
				if (UILinkPointNavigator.Pages[id].IsValid())
				{
					UILinkPointNavigator.Pages[id].Update();
				}
			}
			foreach (int id in PageIds)
			{
				UILinkPage page = UILinkPointNavigator.Pages[id];
				if (!page.IsValid())
				{
					Console.WriteLine("[ins-page] state=" + name + " page=" + id + " invalid");
					continue;
				}
				// The game shows the texts of the navigator's current page only (UILinkPointNavigator.GetInstructions reads
				// CurrentPage and CurrentPoint, and the page handlers read the navigator's CurrentPoint too, e.g. the inventory
				// text of page 0, UILinksInitializer.cs 199-204). So each valid page is made current for its own texts, and the
				// navigator's page and point are restored after it.
				int point = page.CurrentPoint;
				int savedPage = UILinkPointNavigator.CurrentPage;
				try
				{
					UILinkPointNavigator.CurrentPage = id;
					string early = page.SpecialInteractions();
					string pointText = page.LinkMap.ContainsKey(point) ? page.LinkMap[point].SpecialInteractions() : "<no point>";
					string late = page.SpecialInteractionsLate();
					string shown = UILinkPointNavigator.GetInstructions();
					Console.WriteLine("[ins-page] state=" + name + " page=" + id + " early=" + early + " point=" + point + ":" + pointText + " late=" + late + " shown=" + shown);
				}
				catch (Exception e)
				{
					// A text that throws in vanilla is printed as an error line (the Rust side must throw the same way).
					string top = (e.StackTrace ?? "").Split('\n')[0].Trim();
					Console.WriteLine("[ins-page] state=" + name + " page=" + id + " point=" + point + " error=" + e.GetType().Name + " at " + top);
				}
				finally
				{
					UILinkPointNavigator.CurrentPage = savedPage;
				}
			}
		}
	}
}
