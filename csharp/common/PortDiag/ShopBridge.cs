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
using Terraria.Graphics.Shaders;
using Terraria.ID;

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
	private static bool _layoutChecked, _layoutOk, _checking;
	private static long _shopNative, _shopManaged, _travelNative, _travelManaged, _chestNative, _chestManaged, _failures;

	/// Called once at startup (from ItemBridge.StartupOnce): the layout and name check.
	internal static void StartupOnce()
	{
		if (!_layoutChecked) CheckLayout();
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
				for (int i = 0; i < items.Length; i++)
				{
					Item it = new Item();
					ItemRecordBridge.Apply(it, ref items[i]);
					it.shopCustomPrice = has[i] != 0 ? (int?)custom[i] : null;
					it.shopSpecialCurrency = currency[i];
					chest.item[i] = it;
				}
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

	private static byte[] ToBytes(bool[] v)
	{
		var r = new byte[v.Length];
		for (int i = 0; i < v.Length; i++) r[i] = (byte)(v[i] ? 1 : 0);
		return r;
	}
}
