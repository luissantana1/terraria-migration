// ABI 41 part 2 (plans/59 step 7, chests and shops): Chest.SetupShop(type) and Chest.SetupTravelShop() run natively
// (rust item/shop_native.rs: trs_shop_setup, trs_travel_shop_setup). The rewriter (mode shops-live) puts a guard at the
// top of both methods: `if (ShopBridge.Live && ShopBridge.TrySetupShop(this, type)) return;` (and the travel form). A
// native run that refuses writes nothing and the managed body runs for that call (counted in ShopBridge).
// The inputs are packed per call: the atoms and the presence tables from ShopPack.g.cs (generated from pristine's read
// paths), the item defaults' tables (Main.projHook, ItemID.Sets.IsAMaterial, the dye tables, the conditions), the
// inventory of the local player, and Main.travelShop / Main.rand for the travel shop. A layout or name mismatch at
// startup turns the bridge off (managed everywhere, counted).
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent.Bestiary;
using Terraria.GameContent.Events;
using Terraria.Graphics.Shaders;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// The Rust #[repr(C)] mirror of ShopInputC (shop_native.rs). Field order and types are the layout; trs_shop_layout checks
// the size. The atom slots are ShopAtom positions (ShopPack.AtomNames), 80 of them (ATOM_SLOTS).
[StructLayout(LayoutKind.Sequential)]
internal struct NativeTownNpc
{
	internal int HomeX, HomeY;
	internal float Cx, Cy;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeShopInput
{
	internal int ShopType, MaxItems;
	internal uint Conditions;
	internal int InfectedSeed, ItemCount;
	internal fixed long Atoms[ShopBridge.AtomSlots];
	internal fixed byte Bestiary[3];
	internal byte* ProjHook;
	internal int ProjLen;
	internal byte* IsAMaterial;
	internal int MaterialLen;
	internal int* DyeArmor;
	internal int* DyeHair;
	internal int DyeLen;
	internal byte* NpcActive;
	internal int NpcLen;
	internal byte* AnyInventory;
	internal int AnyLen;
	internal NativeTownNpc* Town;
	internal int TownLen;
	internal int ScanW, ScanH;
	internal int* Travel;
	internal int TravelLen;
}

internal static unsafe class ShopBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_shop_layout(int* inputSize, int* recordSize, int* rngSize);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_shop_atom_count();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_shop_atom_name(int index, byte* buf, int cap);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_shop_setup(NativeShopInput* input, NativeItemRecord* inventory, int invLen, NativeItemRecord* outItems, int* outCustom, byte* outHas, int* outCurrency, int outLen);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_is_empty(NativeItemRecord* items, int len, byte* outEmpty);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_fill_with_empty(NativeItemRecord* items, int len, byte* outGotSet);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_travel_shop_setup(NativeNpcRng* rng, float luck, byte* flags, int flagsLen, int* shop, int shopLen);

	internal const int AtomSlots = 80;
	private const int CodeOk = 0;
	private const int BestiaryCount = 3;

	private static readonly bool LiveEnv = PortDiagEnv.Get("SHOPS_LIVE") == "1";
	private static bool _layoutChecked, _layoutOk, _checking, _exitHooked;
	private static long _shopNative, _shopManaged, _travelNative, _travelManaged, _chestNative, _chestManaged, _failures;

	/// Called once at startup (from ItemBridge.StartupOnce): the layout and name check.
	internal static void StartupOnce()
	{
		if (!_layoutChecked) CheckLayout();
		if (SweepEnv && !_sweepDone && _layoutOk) RunSweep();
		if (LiveEnv && !_exitHooked)
		{
			_exitHooked = true;
			AppDomain.CurrentDomain.ProcessExit += (sender, e) => Console.WriteLine("[SHOPS] counters: " + Counters());
		}
	}

	/// The rewriter's guard: the native route is on for this call (SHOPS_LIVE=1, not inside a sweep).
	internal static bool Live => LiveEnv && !_checking;

	/// Counters for the run log: native and managed calls of each body, and refusals.
	internal static string Counters() =>
		"shop native " + _shopNative + ", managed " + _shopManaged + "; travel native " + _travelNative + ", managed " + _travelManaged +
		"; chest native " + _chestNative + ", managed " + _chestManaged + "; failures " + _failures;

	private static void CheckLayout()
	{
		_layoutChecked = true;
		int inSize, recSize, rngSize;
		if (trs_shop_layout(&inSize, &recSize, &rngSize) != 0) { Console.WriteLine("[SHOPS] layout export failed: shop route off"); return; }
		bool sizes = inSize == sizeof(NativeShopInput) && recSize == sizeof(NativeItemRecord) && rngSize == sizeof(NativeNpcRng);
		bool names = trs_shop_atom_count() == ShopPack.AtomNames.Length;
		if (names)
		{
			byte[] buf = new byte[256];
			for (int i = 0; i < ShopPack.AtomNames.Length && names; i++)
			{
				int n;
				fixed (byte* p = buf) n = trs_shop_atom_name(i, p, buf.Length);
				names = n >= 0 && System.Text.Encoding.ASCII.GetString(buf, 0, n) == ShopPack.AtomNames[i];
			}
		}
		_layoutOk = sizes && names && ShopPack.AtomNames.Length <= AtomSlots;
		if (!_layoutOk) Console.WriteLine("[SHOPS] layout or atom-name mismatch (input " + inSize + "/" + sizeof(NativeShopInput) + ", record " + recSize + "/" + sizeof(NativeItemRecord) + ", rng " + rngSize + "/" + sizeof(NativeNpcRng) + ", names " + names + "): shop route off");
		else Console.WriteLine("[SHOPS] layout self-check: " + ShopPack.AtomNames.Length + " atoms, input " + inSize + " bytes, names match");
	}

	/// The Chest.SetupShop(type) hook. False when nothing was written (the managed body runs for this call).
	internal static bool TrySetupShop(Chest chest, int type)
	{
		if (!_layoutChecked) CheckLayout();
		if (!_layoutOk || chest == null || chest.item == null || chest.item.Length != chest.maxItems || chest.maxItems <= 0)
		{
			_shopManaged++;
			return false;
		}
		int code;
		try
		{
			code = RunShop(chest, type, out NativeItemRecord[] items, out int[] custom, out byte[] has, out int[] currency);
			if (code == CodeOk)
			{
				Item[] applied = NativeItems(items, custom, has, currency);
				for (int i = 0; i < applied.Length; i++) chest.item[i] = applied[i];
			}
		}
		catch (Exception e)
		{
			Console.WriteLine("[SHOPS] native shop threw: " + e.GetType().Name + ": " + e.Message + " (managed for this call)");
			_failures++;
			_shopManaged++;
			return false;
		}
		if (code != CodeOk)
		{
			_failures++;
			_shopManaged++;
			Console.WriteLine("[SHOPS] native refused shop " + type + " (code " + code + "): managed for this call");
			return false;
		}
		_shopNative++;
		return true;
	}

	/// The native stock as managed Items: the record, then the custom price (`has` marks one) and the currency.
	private static Item[] NativeItems(NativeItemRecord[] items, int[] custom, byte[] has, int[] currency)
	{
		var r = new Item[items.Length];
		for (int i = 0; i < items.Length; i++)
		{
			Item it = new Item();
			ItemRecordBridge.Apply(it, ref items[i]);
			it.shopCustomPrice = has[i] != 0 ? (int?)custom[i] : null;
			it.shopSpecialCurrency = currency[i];
			r[i] = it;
		}
		return r;
	}

	private static int RunShop(Chest chest, int type, out NativeItemRecord[] items, out int[] custom, out byte[] has, out int[] currency)
	{
		int n = chest.maxItems;
		items = new NativeItemRecord[n];
		custom = new int[n];
		has = new byte[n];
		currency = new int[n];

		var input = default(NativeShopInput);
		input.ShopType = type;
		input.MaxItems = n;
		input.Conditions = ItemDefaultsBridge.Conditions();
		input.InfectedSeed = Main.infectedSeed ? 1 : 0;
		input.ItemCount = ItemID.Count;
		var atoms = new long[AtomSlots];
		ShopPack.Atoms(n, atoms);

		bool[] hook = Main.projHook;
		bool[] material = ItemID.Sets.IsAMaterial;
		var proj = ToBytes(hook);
		var mat = ToBytes(material);
		var dyeA = new int[ItemID.Count];
		var dyeH = new int[ItemID.Count];
		for (int t = 0; t < ItemID.Count; t++)
		{
			dyeA[t] = GameShaders.Armor.GetShaderIdFromItemId(t);
			dyeH[t] = GameShaders.Hair.GetShaderIdFromItemId(t);
		}
		var npc = ShopPack.NpcActive(NPCID.Count);
		var any = ShopPack.AnyInventory(ItemID.Count);
		NativeTownNpc[] town = ShopPack.TownNpcs();
		int[] travel = ShopPack.Travel();
		byte[] bestiary = ShopPack.Bestiary();
		Player lp = Main.LocalPlayer;
		var inv = new NativeItemRecord[lp.inventory.Length];
		for (int i = 0; i < inv.Length; i++) ItemRecordBridge.Pack(lp.inventory[i] ?? new Item(), ref inv[i]);

		fixed (long* a = atoms)
		fixed (byte* pr = proj, mt = mat, np = npc, an = any, bs = bestiary)
		fixed (int* dA = dyeA, dH = dyeH, tr = travel, cu = currency, cs = custom)
		fixed (NativeTownNpc* tw = town)
		fixed (NativeItemRecord* iv = inv, oi = items)
		fixed (byte* oh = has)
		{
			for (int k = 0; k < AtomSlots; k++) input.Atoms[k] = a[k];
			for (int k = 0; k < BestiaryCount; k++) input.Bestiary[k] = bs[k];
			input.ProjHook = pr; input.ProjLen = proj.Length;
			input.IsAMaterial = mt; input.MaterialLen = mat.Length;
			input.DyeArmor = dA; input.DyeHair = dH; input.DyeLen = ItemID.Count;
			input.NpcActive = np; input.NpcLen = npc.Length;
			input.AnyInventory = an; input.AnyLen = any.Length;
			input.Town = tw; input.TownLen = town.Length;
			input.ScanW = SceneMetrics.ZoneScanSize.X; input.ScanH = SceneMetrics.ZoneScanSize.Y;
			input.Travel = tr; input.TravelLen = travel.Length;
			return trs_shop_setup(&input, iv, inv.Length, oi, cs, oh, cu, n);
		}
	}

	/// The Chest.SetupTravelShop() hook. False when nothing was written (the managed body runs for this call).
	internal static bool TrySetupTravelShop()
	{
		if (!_layoutChecked) CheckLayout();
		if (!_layoutOk) { _travelManaged++; return false; }
		NativeNpcRng rng = NpcBridge.ReadRng();
		int code;
		try
		{
			float luck = Player.GetPlayerWithHighestLuck().luck;
			var flagsB = new bool[TravelShopPack.FlagNames.Length];
			TravelShopPack.Flags(flagsB);
			byte[] flags = ToBytes(flagsB);
			int[] shop = Main.travelShop;
			fixed (byte* f = flags)
			fixed (int* s = shop)
			{
				code = trs_travel_shop_setup(&rng, luck, f, flags.Length, s, shop.Length);
			}
		}
		catch (Exception e)
		{
			Console.WriteLine("[SHOPS] native travel shop threw: " + e.GetType().Name + ": " + e.Message + " (managed for this call)");
			_failures++;
			_travelManaged++;
			return false;
		}
		if (code != CodeOk)
		{
			// Nothing was written (the export writes Main.rand and the stock only on success).
			_failures++;
			_travelManaged++;
			Console.WriteLine("[SHOPS] native refused travel shop (code " + code + "): managed for this call");
			return false;
		}
		NpcBridge.WriteRng(ref rng);
		_travelNative++;
		return true;
	}

	/// Chest.IsEmpty() over the packed slots (`IsAir` per record). False when nothing was written (managed runs).
	internal static bool TryChestIsEmpty(Chest chest, out bool empty)
	{
		empty = false;
		if (!_layoutChecked) CheckLayout();
		if (!_layoutOk || chest == null || chest.item == null || chest.item.Length < chest.maxItems || chest.item.Length == 0 || !PackedSlots(chest, out NativeItemRecord[] recs))
		{
			_chestManaged++;
			return false;
		}
		byte o = 0;
		int code;
		fixed (NativeItemRecord* r = recs) code = trs_chest_is_empty(r, recs.Length, &o);
		if (code != CodeOk)
		{
			_failures++;
			_chestManaged++;
			Console.WriteLine("[SHOPS] native refused Chest.IsEmpty (code " + code + "): managed for this call");
			return false;
		}
		empty = o != 0;
		_chestNative++;
		return true;
	}

	/// Chest.FillWithEmptyInstances() (a new air item per slot, `_itemsGotSet` true). The native fill writes the records;
	/// each is applied to a new Item. False when nothing was written (managed runs).
	internal static bool TryFillWithEmpty(Chest chest, out bool gotSet)
	{
		gotSet = false;
		if (!_layoutChecked) CheckLayout();
		if (!_layoutOk || chest == null || chest.item == null || chest.item.Length < chest.maxItems || chest.maxItems < 0)
		{
			_chestManaged++;
			return false;
		}
		var recs = new NativeItemRecord[chest.maxItems];
		byte g = 0;
		int code;
		fixed (NativeItemRecord* r = recs) code = trs_chest_fill_with_empty(r, recs.Length, &g);
		if (code != CodeOk)
		{
			_failures++;
			_chestManaged++;
			Console.WriteLine("[SHOPS] native refused Chest.FillWithEmptyInstances (code " + code + "): managed for this call");
			return false;
		}
		for (int i = 0; i < recs.Length; i++)
		{
			Item it = new Item();
			ItemRecordBridge.Apply(it, ref recs[i]);
			chest.item[i] = it;
		}
		gotSet = g != 0;
		_chestNative++;
		return true;
	}

	/// The records of the chest's first `maxItems` slots (false when a slot is null: the managed body throws there).
	private static bool PackedSlots(Chest chest, out NativeItemRecord[] recs)
	{
		recs = new NativeItemRecord[chest.maxItems];
		for (int i = 0; i < recs.Length; i++)
		{
			if (chest.item[i] == null) return false;
			ItemRecordBridge.Pack(chest.item[i], ref recs[i]);
		}
		return true;
	}

	private static bool SameRngState(NativeNpcRng a, NativeNpcRng b) => ItemBridge.SameRng(&a, &b);

	private static byte[] ToBytes(bool[] v)
	{
		var r = new byte[v.Length];
		for (int i = 0; i < v.Length; i++) r[i] = (byte)(v[i] ? 1 : 0);
		return r;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// The sweep (SHOPS_SWEEP=1, at startup). Shops: every shop type (0..26) over world-knob combos, inventories, NPC
	// presence and bestiary states; managed Chest.SetupShop on a scratch chest against native from the same state. The
	// compared end state: each slot's type, stack, prefix, value, isAShopItem and custom price and currency, in order;
	// the RNG before and after both; and the packed atoms before and after the managed run (the body must not write
	// world state). Travel: SetupTravelShop for each combo, luck value and seed, the stock and the RNG after.
	// The world, player, NPC array and bestiary tracker are replaced for the sweep and restored afterwards.

	private static readonly bool SweepEnv = PortDiagEnv.Get("SHOPS_SWEEP") == "1";
	private static bool _sweepDone;
	private static long _sweepCases, _sweepMismatch, _sweepAtomsMutated, _travelCases, _travelMismatch;
	private static long _sweepStockItems, _sweepNativeOk, _sweepNativeRefused, _sweepThrew, _travelStockItems, _travelNativeOk;
	private static readonly Dictionary<string, int> _sweepTags = new Dictionary<string, int>();
	private static readonly SortedSet<int> _sweepTypes = new SortedSet<int>();
	private const int SweepShopTypeCount = 27;
	private const int SweepMaxItems = 40;
	private static readonly long[] _perTypeStock = new long[SweepShopTypeCount];

	// The world knobs the atoms and the travel flags read. Each is a (set, get) pair so the sweep can restore them.
	private static readonly (Action<bool> Set, Func<bool> Get)[] Knobs =
	{
		(v => Main.hardMode = v, () => Main.hardMode),
		(v => Main.getGoodWorld = v, () => Main.getGoodWorld),
		(v => Main.dontStarveWorld = v, () => Main.dontStarveWorld),
		(v => Main.tenthAnniversaryWorld = v, () => Main.tenthAnniversaryWorld),
		(v => Main.remixWorld = v, () => Main.remixWorld),
		(v => Main.notTheBeesWorld = v, () => Main.notTheBeesWorld),
		(v => Main.halloween = v, () => Main.halloween),
		(v => Main.xMas = v, () => Main.xMas),
		(v => Main.snowMoon = v, () => Main.snowMoon),
		(v => Main.pumpkinMoon = v, () => Main.pumpkinMoon),
		(v => Main.dayTime = v, () => Main.dayTime),
		(v => Main.bloodMoon = v, () => Main.bloodMoon),
		(v => Main.eclipse = v, () => Main.eclipse),
		(v => Main.infectedSeed = v, () => Main.infectedSeed),
		(v => Main.vampireSeed = v, () => Main.vampireSeed),
		(v => NPC.downedBoss1 = v, () => NPC.downedBoss1),
		(v => NPC.downedBoss2 = v, () => NPC.downedBoss2),
		(v => NPC.downedBoss3 = v, () => NPC.downedBoss3),
		(v => NPC.downedDeerclops = v, () => NPC.downedDeerclops),
		(v => NPC.downedFrost = v, () => NPC.downedFrost),
		(v => NPC.downedMartians = v, () => NPC.downedMartians),
		(v => NPC.downedMechBoss1 = v, () => NPC.downedMechBoss1),
		(v => NPC.downedMechBoss2 = v, () => NPC.downedMechBoss2),
		(v => NPC.downedMechBoss3 = v, () => NPC.downedMechBoss3),
		(v => NPC.downedMechBossAny = v, () => NPC.downedMechBossAny),
		(v => NPC.downedMoonlord = v, () => NPC.downedMoonlord),
		(v => NPC.downedQueenBee = v, () => NPC.downedQueenBee),
		(v => NPC.downedSlimeKing = v, () => NPC.downedSlimeKing),
		(v => NPC.downedPlantBoss = v, () => NPC.downedPlantBoss),
		(v => NPC.downedGolemBoss = v, () => NPC.downedGolemBoss),
		(v => NPC.downedAncientCultist = v, () => NPC.downedAncientCultist),
		(v => NPC.downedClown = v, () => NPC.downedClown),
		(v => NPC.downedPirates = v, () => NPC.downedPirates),
		(v => NPC.downedQueenSlime = v, () => NPC.downedQueenSlime),
		(v => NPC.downedTowerSolar = v, () => NPC.downedTowerSolar),
		(v => NPC.peddlersSatchelWasUsed = v, () => NPC.peddlersSatchelWasUsed),
		(v => WorldGen.shadowOrbSmashed = v, () => WorldGen.shadowOrbSmashed),
		(v => WorldGen.crimson = v, () => WorldGen.crimson),
		(v => Main.raining = v, () => Main.raining),
		(v => Main._shouldUseStormMusic = v, () => Main._shouldUseStormMusic),
		(v => Main._shouldUseWindyDayMusic = v, () => Main._shouldUseWindyDayMusic),
		(v => LanternNight.GenuineLanterns = v, () => LanternNight.GenuineLanterns),
		(v => BirthdayParty.GenuineParty = v, () => BirthdayParty.GenuineParty),
	};

	// The bestiary entries and the NPC types and item ids the presence and inventory variants use.
	private static readonly int[] NpcSetTypes = { 17, 18, 19, 20, 22, 37, 38, 54, 107, 108, 124, 142, 160, 207, 208, 209, 228, 229, 353, 369, 550, 579, 633 };
	private static readonly int[] InventoryIds = { 88, 87, 35, 1991, 3509, 3506, 8, 4388, 28, 188, 110, 189, 40, 4918, 4875, 4916, 4921, 1, 5, 7, 300, 500, 1000, 2000, 3000, 4000, 5000, 6000 };

	/// Deterministic pseudo-random bit for (combo, knob). Combo 0 is all false, combo 1 all true.
	private static bool Bit(int combo, int k)
	{
		if (combo == 0) return false;
		if (combo == 1) return true;
		uint h = (uint)(combo + 1) * 0x9E3779B1u ^ (uint)(k + 1) * 0x85EBCA77u;
		h ^= h >> 15; h *= 0x2C1B3C6Du; h ^= h >> 12;
		return (h & 1) != 0;
	}

	private const int SweepCombos = 24;

	// Main.expertMode is read-only: its difficulty override is set (and restored) instead.
	private static readonly FieldInfo DifficultyOverride = typeof(Main).GetField("_gameModeDifficultyOverride", BindingFlags.NonPublic | BindingFlags.Static);

	private static void SetKnobs(int combo)
	{
		for (int k = 0; k < Knobs.Length; k++) Knobs[k].Set(Bit(combo, k));
		DifficultyOverride.SetValue(null, Bit(combo, 99) ? (float?)GameDifficultyLevel.Expert : null);
		Main.moonPhase = combo % 8;
		Main.time = 1000.0 + combo * 1700.0;
		Main.rockLayer = 120.0 + combo * 37.0;
		Main.worldSurface = 90.0 + combo * 11.0;
	}

	/// The scratch local player for a combo and inventory variant (zones, stats, position, inventory).
	private static void SetPlayer(Player p, int combo, int inv, float luck)
	{
		p.active = true;
		p.luck = luck;
		p.team = combo % 5;
		p.statLifeMax = 200 + 20 * (combo % 4);
		p.statManaMax = 20 + 40 * (combo % 3);
		p.golferScoreAccumulated = combo * 3;
		p.ateArtisanBread = Bit(combo, 60);
		p.position = new Vector2(100f + combo * 70f, 800f - combo * 30f);
		p.ZoneBeach = Bit(combo, 63);
		p.ZoneCorrupt = Bit(combo, 64);
		p.ZoneCrimson = Bit(combo, 65);
		p.ZoneDesert = Bit(combo, 66);
		p.ZoneGlowshroom = Bit(combo, 67);
		p.ZoneGraveyard = Bit(combo, 68);
		p.ZoneHallow = Bit(combo, 69);
		p.ZoneJungle = Bit(combo, 70);
		p.ZoneSkyHeight = Bit(combo, 71);
		p.ZoneSnow = Bit(combo, 72);
		p.ZoneUnderworldHeight = Bit(combo, 73);
		for (int i = 0; i < p.inventory.Length; i++) p.inventory[i] = new Item();
		if (inv == 1)
		{
			int[] coins = { 71, 72, 73, 74 };
			int[] stacks = { 99, 99, 50, 3 };
			for (int i = 0; i < coins.Length; i++) { p.inventory[i].SetDefaults(coins[i]); p.inventory[i].stack = stacks[i]; }
		}
		else if (inv == 2)
		{
			for (int i = 0; i < p.inventory.Length; i++)
			{
				p.inventory[i].SetDefaults(InventoryIds[i % InventoryIds.Length]);
				p.inventory[i].stack = 1 + i % 5;
			}
		}
	}

	/// The NPC array for a presence variant: 0 none active, 1 the NpcSetTypes present once each.
	private static void SetNpcs(NPC[] arr, int variant)
	{
		for (int i = 0; i < arr.Length; i++) arr[i] = new NPC();
		if (variant != 1) return;
		for (int k = 0; k < NpcSetTypes.Length && k < arr.Length; k++)
		{
			arr[k].SetDefaults(NpcSetTypes[k]);
			arr[k].active = true;
		}
	}

	/// The bestiary tracker for a state: 0 fresh, 1 sights of 585 and 583, 2 a kill of 584 and a sight of 585.
	private static BestiaryUnlocksTracker BestiaryState(int state)
	{
		var t = new BestiaryUnlocksTracker();
		if (state == 0) return t;
		var a = new NPC();
		a.SetDefaults(585);
		t.Sights.RegisterWasNearby(a);
		if (state == 1)
		{
			var b = new NPC();
			b.SetDefaults(583);
			t.Sights.RegisterWasNearby(b);
		}
		else
		{
			var k = new NPC();
			k.SetDefaults(584);
			t.Kills.RegisterKill(k);
		}
		return t;
	}

	private static void RunSweep()
	{
		_sweepDone = true;
		_checking = true;
		var savedRand = Main.rand;
		var savedPlayers = Main.player;
		var savedMyPlayer = Main.myPlayer;
		var savedNpc = Main.npc;
		var savedTracker = Main.BestiaryTracker;
		var savedTravel = (int[])Main.travelShop.Clone();
		var savedKnobs = new bool[Knobs.Length];
		for (int k = 0; k < Knobs.Length; k++) savedKnobs[k] = Knobs[k].Get();
		double savedTime = Main.time, savedRock = Main.rockLayer, savedSurface = Main.worldSurface;
		object savedDifficulty = DifficultyOverride.GetValue(null);
		int savedMoon = Main.moonPhase;
		try
		{
			var players = new Player[savedPlayers.Length];
			for (int i = 0; i < players.Length; i++) players[i] = new Player();
			Main.player = players;
			Main.myPlayer = 0;
			Player scratch = players[0];
			Main.npc = new NPC[savedNpc.Length];
			var chest = Chest.CreateShop();
			// Shop type 19 (the travelling merchant) copies Main.travelShop, which the server rolls at world load
			// (WorldGen.cs 5185) outside the oracle's pinned state: pin it to a fixed stock for the shop phase so the
			// stock counts repeat run to run. The travel phase below restores and rolls its own states.
			Array.Clear(Main.travelShop, 0, Main.travelShop.Length);
			int[] pinnedTravel = { 2214, 2215, 2216, 2217, 2223, 2272, 2266, 3262 };
			Array.Copy(pinnedTravel, Main.travelShop, Math.Min(pinnedTravel.Length, Main.travelShop.Length));
			var pre = new long[AtomSlots];
			var post = new long[AtomSlots];

			for (int combo = 0; combo < SweepCombos; combo++)
			{
				SetKnobs(combo);
				for (int inv = 0; inv < 3; inv++)
				{
					SetPlayer(scratch, combo, inv, 0f);
					for (int npcSet = 0; npcSet < 2; npcSet++)
					{
						SetNpcs(Main.npc, npcSet);
						for (int bs = 0; bs < 3; bs++)
						{
							Main.BestiaryTracker = BestiaryState(bs);
							for (int type = 0; type < SweepShopTypeCount; type++)
							{
								_sweepCases++;
								string bad = ShopCase(combo, inv, npcSet, bs, type, chest, pre, post);
								if (bad != null)
								{
									_sweepMismatch++;
									string tag = "type " + type + ": " + bad.Split(':')[1].Split('\n')[0].Trim();
									_sweepTags[tag] = _sweepTags.TryGetValue(tag, out int tc) ? tc + 1 : 1;
									_sweepTypes.Add(type);
									if (_sweepMismatch <= 10) Console.WriteLine("[SHOPS] mismatch " + bad);
								}
							}
						}
					}
				}
			}

			float[] lucks = { 0f, 0.5f, 2f };
			int[] seeds = { 1, 2, 7, 99, 4242, 12345, 65537, 777, 31, 1000003, 8, 5 };
			for (int combo = 0; combo < SweepCombos; combo++)
			{
				SetKnobs(combo);
				for (int li = 0; li < lucks.Length; li++)
				{
					SetPlayer(scratch, combo, 0, lucks[li]);
					foreach (int seed in seeds)
					{
						_travelCases++;
						string bad = TravelCase(seed, lucks[li], savedTravel);
						if (bad != null)
						{
							_travelMismatch++;
							if (_travelMismatch <= 10) Console.WriteLine("[SHOPS] travel mismatch combo " + combo + " luck " + lucks[li] + " seed " + seed + ": " + bad);
						}
					}
				}
			}
		}
		finally
		{
			for (int k = 0; k < Knobs.Length; k++) Knobs[k].Set(savedKnobs[k]);
			DifficultyOverride.SetValue(null, savedDifficulty);
			Main.time = savedTime; Main.rockLayer = savedRock; Main.worldSurface = savedSurface; Main.moonPhase = savedMoon;
			Main.player = savedPlayers;
			Main.myPlayer = savedMyPlayer;
			Main.npc = savedNpc;
			Main.BestiaryTracker = savedTracker;
			Main.travelShop = savedTravel;
			Main.rand = savedRand;
			_checking = false;
		}
		Console.WriteLine("[SHOPS] sweep: cases " + _sweepCases + ", mismatches " + _sweepMismatch + ", atoms mutated " + _sweepAtomsMutated
			+ "; native ok " + _sweepNativeOk + ", refused " + _sweepNativeRefused + ", managed threw " + _sweepThrew + ", non-empty stock slots " + _sweepStockItems
			+ "; travel cases " + _travelCases + ", mismatches " + _travelMismatch + ", non-empty first slot " + _travelStockItems + "; shop types with mismatches: " + string.Join(" ", _sweepTypes));
		foreach (var kv in _sweepTags) Console.WriteLine("[SHOPS] sweep tag: " + kv.Key + " = " + kv.Value);
		Console.WriteLine("[SHOPS] sweep stock per type: " + string.Join(" ", _perTypeStock));
	}

	/// One shop type in one state. Null when the managed body and native agree; otherwise the verdict.
	private static string ShopCase(int combo, int inv, int npcSet, int bs, int type, Chest chest, long[] pre, long[] post)
	{
		chest.maxItems = SweepMaxItems;
		chest.item = new Item[SweepMaxItems];
		ShopPack.Atoms(SweepMaxItems, pre);
		NativeNpcRng r0 = NpcBridge.ReadRng();

		bool managedThrew = false;
		string managedErr = null;
		try { chest.SetupShop(type); }
		catch (Exception e) { managedThrew = true; managedErr = e.GetType().Name; }
		NativeNpcRng r1 = NpcBridge.ReadRng();
		ShopPack.Atoms(SweepMaxItems, post);
		bool mutated = false;
		for (int i = 0; i < pre.Length; i++) if (pre[i] != post[i]) mutated = true;
		if (mutated) _sweepAtomsMutated++;
		List<string> managedSlots = SlotList(chest.item);

		NativeItemRecord[] items;
		int[] custom, currency;
		byte[] has;
		int code = RunShop(chest, type, out items, out custom, out has, out currency);
		NativeNpcRng r2 = NpcBridge.ReadRng();
		List<string> nativeSlots = null;
		if (code == CodeOk) nativeSlots = SlotList(NativeItems(items, custom, has, currency));
		if (code == CodeOk) _sweepNativeOk++; else _sweepNativeRefused++;
		if (managedThrew) _sweepThrew++;
		foreach (Item it in chest.item) if (it.type != 0) { _sweepStockItems++; _perTypeStock[type]++; }

		string where = " combo " + combo + " inv " + inv + " npc " + npcSet + " bestiary " + bs + ": ";
		string verdict = null;
		if (managedThrew != (code != CodeOk))
			verdict = "fault mismatch (managed threw " + managedErr + ", native code " + code + ")";
		else if (mutated) verdict = "atoms mutated by the managed body";
		else if (code == CodeOk && !SameList(managedSlots, nativeSlots)) verdict = "stock differs" + FirstDiff(managedSlots, nativeSlots);
		else if (!SameRngState(r0, r1) || !SameRngState(r0, r2)) verdict = "rng position";
		if (verdict == null) return null;
		return "type " + type + where + verdict;
	}

	/// The slot list of a managed stock, one line per slot (the comparison's form).
	private static List<string> SlotList(Item[] arr)
	{
		var list = new List<string>();
		for (int i = 0; i < arr.Length; i++)
		{
			Item it = arr[i];
			list.Add(i + ":" + it.type + "/" + it.stack + "/" + it.prefix + "/" + it.value + "/" + it.isAShopItem + "/" + (it.shopCustomPrice.HasValue ? it.shopCustomPrice.Value.ToString() : "-") + "/" + it.shopSpecialCurrency);
		}
		return list;
	}

	private static bool SameList(List<string> a, List<string> b)
	{
		if (a.Count != b.Count) return false;
		for (int i = 0; i < a.Count; i++) if (a[i] != b[i]) return false;
		return true;
	}

	private static string FirstDiff(List<string> a, List<string> b)
	{
		for (int i = 0; i < Math.Min(a.Count, b.Count); i++)
			if (a[i] != b[i]) return " (slot " + i + ": managed " + a[i] + ", native " + b[i] + ")";
		return " (length " + a.Count + " vs " + b.Count + ")";
	}

	/// The travel shop in one state: managed on Main.travelShop from the same RNG, then native from that state.
	private static string TravelCase(int seed, float luck, int[] savedTravel)
	{
		bool managedThrew = false;
		string managedErr = null;
		Array.Copy(savedTravel, Main.travelShop, savedTravel.Length);
		Main.rand = new UnifiedRandom(seed);
		try { Chest.SetupTravelShop(); }
		catch (Exception e) { managedThrew = true; managedErr = e.GetType().Name; }
		int[] managedShop = (int[])Main.travelShop.Clone();
		foreach (int t in managedShop) if (t != 0) _travelStockItems++;
		NativeNpcRng r1 = NpcBridge.ReadRng();

		Array.Copy(savedTravel, Main.travelShop, savedTravel.Length);
		Main.rand = new UnifiedRandom(seed);
		NativeNpcRng rng = NpcBridge.ReadRng();
		int[] shop = (int[])savedTravel.Clone();
		int code = TravelNative(ref rng, luck, shop);
		NativeNpcRng r2 = rng;

		string verdict = null;
		if (managedThrew != (code != CodeOk)) verdict = "fault mismatch (managed threw " + managedErr + ", native code " + code + ")";
		else if (code == CodeOk && !SameInts(managedShop, shop)) verdict = "stock differs";
		else if (code == CodeOk && !SameRngState(r1, r2)) verdict = "rng position";
		if (verdict == null) return null;
		return verdict;
	}

	private static bool SameInts(int[] a, int[] b)
	{
		if (a.Length != b.Length) return false;
		for (int i = 0; i < a.Length; i++) if (a[i] != b[i]) return false;
		return true;
	}

	/// The native travel shop from `rng` (advanced in place) and `shop` (in/out), nothing written to the game.
	private static int TravelNative(ref NativeNpcRng rng, float luck, int[] shop)
	{
		var flagsB = new bool[TravelShopPack.FlagNames.Length];
		TravelShopPack.Flags(flagsB);
		byte[] flags = ToBytes(flagsB);
		fixed (NativeNpcRng* r = &rng)
		fixed (byte* f = flags)
		fixed (int* s = shop)
		{
			return trs_travel_shop_setup(r, luck, f, flags.Length, s, shop.Length);
		}
	}
}
