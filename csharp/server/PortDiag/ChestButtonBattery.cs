using System;
using System.Collections.Generic;
using System.Reflection;
using Terraria.ID;
using Terraria.UI;

namespace Terraria.PortDiag;

// Plan 70 8d2e E-a and E-b: the chest button battery (kind G, command kind 8, entry 902; decision 43). Button 4 (Sort) is the native
// entry that runs vanilla `ItemSorting.SortChest` as host CALL op 9. Buttons 1 (DepositAll) and 2 (QuickStack) are native (E-b)
// unless the state needs MoveCoins (a coin in the target container, for DepositAll; a coin in a bank, for QuickStack) or netMode 1 or
// nothing open; buttons 0 (LootAll) and 3 (Restock) and unknown ids decline before any write (E-c).
// Each state is built twice on the census player (acting as the local player, with the chest open): arm A is vanilla (the managed
// `ItemSorting.SortChest()` for button 4, `ChestUI.DepositAll()` for 1, `ChestUI.QuickStack()` for 2, nothing for the declined ids),
// arm B is `PlayerSlotCalls.RunChestButton` on the same state (the inventory is restored to the state before arm A). Compared: the
// owner's inventory and the bytes of every container (the world chest and the four banks; presence and each `ItemRecord` byte),
// and the coin-slot effects (`CoinSlot.ForceSlotState` on the inventory slots 10..49, read through `CoinSlot.InventoryEntries`).
// The sound 7 of a move is not captured (the headless server has no sound hook); it is the same command at the same point as in
// the native code, and the Rust unit tests check the command order.
// Prints `[CHEST-BUTTON-CODEC]`, `[CHEST-BUTTON-BATTERY] sort ...`, `[CHEST-BUTTON-BATTERY] buttons 0, 3 and unknown ...`,
// `[CHEST-BUTTON-BATTERY] buttons 1-2 ...`, the mismatch lines and the total line
// `[CHEST-BUTTON-BATTERY] states N, native N, declined N, managed-only N, failed N, mismatches N, effect mismatches N, effects compared N`.
// Switches: `CHEST_BUTTON_BATTERY=0` skips it; `CHEST_BUTTON_NEG=1` (in PlayerSlotCalls.AfterChestButton) must make it fail.
internal static unsafe class ChestButtonBattery
{
	private const int Sort = ChestButtonCommand.Sort;
	private const int Deposit = ChestButtonCommand.DepositAll, Quick = ChestButtonCommand.QuickStack;
	private const int InvFirst = 10, InvEnd = 50, InvQuickEnd = 54;

	private enum Mix { Mixed, Empty, Full, Favourites, Coins, Ammo, Clean }

	private enum InvMix { None, Stacks, Favourites, NoStack, Empty, Ammo }

	private sealed class CState
	{
		internal string Name;
		internal int Chest, Button;
		internal Mix Rows;
		internal InvMix Inv;
		internal bool Native;
		internal int Category => Button == Sort ? 0 : (Button == Deposit || Button == Quick) ? 1 : 2;
	}

	private static Item It(int type, int stack, bool fav = false)
	{
		Item i = new Item();
		i.SetDefaults(type);
		i.stack = stack;
		i.favorited = fav;
		return i;
	}

	/// The rows of one container: the mix, every other slot empty. The same call gives the same rows on both arms.
	private static void Fill(Item[] arr, Mix mix)
	{
		for (int i = 0; i < arr.Length; i++) arr[i] = new Item();
		switch (mix)
		{
			case Mix.Mixed:
				arr[0] = It(ItemID.Wood, 20); arr[1] = It(ItemID.DirtBlock, 5); arr[2] = It(ItemID.DirtBlock, 1, fav: true);
				arr[3] = It(ItemID.IronBar, 7); arr[4] = It(ItemID.CopperCoin, 10); arr[5] = It(ItemID.DirtBlock, 999);
				arr[8] = It(ItemID.CopperCoin, 30); arr[9] = It(ItemID.CopperHelmet, 1);
				break;
			case Mix.Empty:
				break;
			case Mix.Full:
				for (int i = 0; i < arr.Length; i++) arr[i] = It(ItemID.Wood + i % 40, 1 + (i * 37) % 99);
				break;
			case Mix.Favourites:
				arr[0] = It(ItemID.Wood, 3, fav: true); arr[2] = It(ItemID.IronBar, 9, fav: true); arr[5] = It(ItemID.DirtBlock, 2);
				arr[7] = It(ItemID.CopperCoin, 5, fav: true); arr[12] = It(ItemID.CopperHelmet, 1, fav: true);
				break;
			case Mix.Coins:
				arr[0] = It(ItemID.CopperCoin, 40); arr[3] = It(ItemID.SilverCoin, 3); arr[6] = It(ItemID.GoldCoin, 1);
				arr[15] = It(ItemID.CopperCoin, 99); arr[20] = It(ItemID.SilverCoin, 50);
				break;
			case Mix.Ammo:
				arr[1] = It(ItemID.WoodenArrow, 200); arr[4] = It(ItemID.MusketBall, 150); arr[6] = It(ItemID.WoodenArrow, 40, fav: true);
				arr[11] = It(ItemID.Wood, 15);
				break;
			case Mix.Clean:
				// No coin: the rows DepositAll and QuickStack merge into and fill (partial stacks, a favourite, a full stack, a helmet).
				arr[0] = It(ItemID.Wood, 20); arr[1] = It(ItemID.DirtBlock, 5); arr[2] = It(ItemID.DirtBlock, 1, fav: true);
				arr[3] = It(ItemID.IronBar, 7); arr[5] = It(ItemID.DirtBlock, 999); arr[7] = It(ItemID.WoodenArrow, 100);
				arr[8] = It(ItemID.CopperHelmet, 1); arr[9] = It(ItemID.Wood, 1);
				break;
		}
	}

	/// The owner's inventory rows 10..53 (the rows DepositAll and QuickStack visit). `None` leaves the inventory as it is.
	private static void FillInv(Item[] inv, InvMix m)
	{
		if (m == InvMix.None) return;
		for (int i = InvFirst; i < InvQuickEnd; i++) inv[i] = new Item();
		switch (m)
		{
			case InvMix.Stacks:
				inv[10] = It(ItemID.Wood, 20); inv[11] = It(ItemID.DirtBlock, 5); inv[12] = It(ItemID.Wood, 3); inv[14] = It(ItemID.IronBar, 7);
				inv[17] = It(ItemID.DirtBlock, 999); inv[18] = It(ItemID.CopperHelmet, 1); inv[19] = It(ItemID.Wood, 4, fav: true);
				inv[20] = It(ItemID.CopperCoin, 30);
				break;
			case InvMix.Favourites:
				inv[10] = It(ItemID.Wood, 20, fav: true); inv[12] = It(ItemID.IronBar, 9, fav: true); inv[13] = It(ItemID.Wood, 2);
				inv[15] = It(ItemID.DirtBlock, 4); inv[16] = It(ItemID.Wood, 9, fav: true);
				break;
			case InvMix.NoStack:
				inv[10] = It(ItemID.CopperHelmet, 1); inv[11] = It(ItemID.CopperHelmet, 1, fav: true); inv[13] = It(ItemID.CopperHelmet, 1);
				break;
			case InvMix.Ammo:
				inv[10] = It(ItemID.WoodenArrow, 200); inv[11] = It(ItemID.MusketBall, 150); inv[12] = It(ItemID.WoodenArrow, 40);
				inv[13] = It(ItemID.Wood, 15);
				break;
			case InvMix.Empty:
				break;
		}
	}

	private static List<CState> States(int world)
	{
		var l = new List<CState>();
		int[] chests = { world, -2, -3, -4, -5 };
		string[] names = { "world chest", "piggy bank", "safe", "defender's forge", "void vault" };
		for (int c = 0; c < chests.Length; c++)
			foreach (Mix m in Enum.GetValues(typeof(Mix)))
				if (m != Mix.Clean) l.Add(new CState { Name = "sort " + names[c] + " " + m, Chest = chests[c], Button = Sort, Rows = m, Native = true });
		l.Add(new CState { Name = "sort with nothing open", Chest = -1, Button = Sort, Rows = Mix.Mixed, Native = true });
		foreach (int b in new[] { ChestButtonCommand.LootAll, ChestButtonCommand.Restock })
		{
			l.Add(new CState { Name = "button " + b + " on the world chest (declined)", Chest = world, Button = b, Rows = Mix.Mixed });
			l.Add(new CState { Name = "button " + b + " on the void vault (declined)", Chest = -5, Button = b, Rows = Mix.Mixed });
		}
		foreach (int b in new[] { 5, 9, -1 })
			l.Add(new CState { Name = "unknown id " + b + " on the world chest (declined)", Chest = world, Button = b, Rows = Mix.Mixed });
		// Plan 70 8d2e E-b: DepositAll and QuickStack. Native unless MoveCoins would move (a coin in the target). The nothing-open state is
		// not run here: vanilla DepositAll dereferences the null container for a stackable item (the crash of run-server-355960.log); the
		// decline is checked by the Rust unit tests instead.
		for (int c = 0; c < chests.Length; c++)
		{
			foreach (InvMix v in new[] { InvMix.Stacks, InvMix.Favourites, InvMix.NoStack })
			{
				Add(l, "deposit all", names[c], chests[c], Deposit, Mix.Clean, v);
				Add(l, "quick stack", names[c], chests[c], Quick, Mix.Clean, v);
			}
			Add(l, "deposit all", names[c], chests[c], Deposit, Mix.Clean, InvMix.Ammo);
			Add(l, "deposit all", names[c], chests[c], Deposit, Mix.Empty, InvMix.Stacks);
			Add(l, "quick stack", names[c], chests[c], Quick, Mix.Empty, InvMix.Stacks);
			Add(l, "deposit all", names[c], chests[c], Deposit, Mix.Coins, InvMix.Stacks);
			Add(l, "quick stack", names[c], chests[c], Quick, Mix.Coins, InvMix.Stacks);
		}
		Add(l, "quick stack", "world chest", world, Quick, Mix.Full, InvMix.Stacks);
		return l;
	}

	/// One E-b state: the native rule. DepositAll is native unless the target has a coin (MoveCoins) and the chest is open; QuickStack
	/// is native unless a bank has a coin. A state with nothing open is a decline (vanilla has no container there).
	private static void Add(List<CState> l, string verb, string where, int chest, int button, Mix rows, InvMix inv)
	{
		bool coins = rows == Mix.Coins;
		bool native = chest != -1 && (button == Deposit ? !coins : (chest >= 0 || !coins));
		l.Add(new CState { Name = verb + " " + where + " " + rows + " " + inv, Chest = chest, Button = button, Rows = rows, Inv = inv, Native = native });
	}

	/// The open container (`chest`) gets the state's rows; the other containers get the mixed rows, so both arms start equal. The
	/// inventory rows of the state are filled when the state has an inventory mix.
	private static void Setup(Player p, CState s, int world)
	{
		foreach (Item[] other in new[] { Main.chest[world].item, p.bank.item, p.bank2.item, p.bank3.item, p.bank4.item }) Fill(other, Mix.Mixed);
		p.chest = s.Chest;
		Item[] target = s.Chest == -1 ? Main.chest[world].item : s.Chest >= 0 ? Main.chest[s.Chest].item : p.GetCurrentContainer().item;
		Fill(target, s.Rows);
		FillInv(p.inventory, s.Inv);
		ChestBridge.BeforeNative();
	}

	/// Deep copy of the owner's inventory (the vanilla arm mutates its items in place).
	private static Item[] DeepItems(Item[] src)
	{
		var r = new Item[src.Length];
		for (int i = 0; i < src.Length; i++) r[i] = src[i] == null ? null : src[i].Clone();
		return r;
	}

	private static void RestoreItems(Item[] dst, Item[] src)
	{
		for (int i = 0; i < dst.Length; i++) dst[i] = src[i] == null ? null : src[i].Clone();
	}

	private static unsafe byte[] RowsBytes(Item[] arr)
	{
		int size = sizeof(NativeItemRecord), stride = size + 1;
		byte[] v = new byte[arr.Length * stride];
		fixed (byte* basePtr = v)
		{
			for (int i = 0; i < arr.Length; i++)
			{
				if (arr[i] == null) continue;
				v[i * stride] = 1;
				ItemRecordBridge.Pack(arr[i], ref *(NativeItemRecord*)(basePtr + i * stride + 1));
			}
		}
		return v;
	}

	/// The owner's inventory and the five containers, each as presence and record bytes.
	private static byte[] Snapshot(Player p, int world)
	{
		var parts = new List<byte[]> { RowsBytes(p.inventory), RowsBytes(Main.chest[world].item), RowsBytes(p.bank.item), RowsBytes(p.bank2.item), RowsBytes(p.bank3.item), RowsBytes(p.bank4.item) };
		int n = 0;
		foreach (byte[] b in parts) n += b.Length;
		byte[] all = new byte[n];
		int at = 0;
		foreach (byte[] b in parts) { Buffer.BlockCopy(b, 0, all, at, b.Length); at += b.Length; }
		return all;
	}

	private static string FirstDiff(byte[] a, byte[] b)
	{
		if (a.Length != b.Length) return "length " + a.Length + " vs " + b.Length;
		for (int k = 0; k < a.Length; k++)
			if (a[k] != b[k]) return "byte " + k + " managed " + a[k] + " native " + b[k];
		return null;
	}

	// The coin slot effects: `CoinSlot.ForceSlotState(slot, 0, item)` writes `InventoryEntries[slot]` (Type, Stack).
	private static readonly FieldInfo CoinInventory = typeof(CoinSlot).GetField("InventoryEntries", BindingFlags.NonPublic | BindingFlags.Static);
	private const int CoinSentinel = -7;

	private static void ResetCoins()
	{
		Item sent = new Item();
		sent.type = CoinSentinel;
		sent.stack = CoinSentinel;
		for (int s = InvFirst; s < InvEnd; s++) CoinSlot.ForceSlotState(s, 0, sent);
	}

	/// The (Type, Stack) of the coin slots 10..49 (the sentinel where nothing was forced).
	private static int[] ReadCoins()
	{
		var arr = (Array)CoinInventory.GetValue(null);
		var v = new int[(InvEnd - InvFirst) * 2];
		for (int s = InvFirst; s < InvEnd; s++)
		{
			object e = arr.GetValue(s);
			v[(s - InvFirst) * 2] = (int)e.GetType().GetField("Type").GetValue(e);
			v[(s - InvFirst) * 2 + 1] = (int)e.GetType().GetField("Stack").GetValue(e);
		}
		return v;
	}

	private static int CoinsForced(int[] v)
	{
		int n = 0;
		for (int k = 0; k < v.Length; k += 2) if (v[k] != CoinSentinel || v[k + 1] != CoinSentinel) n++;
		return n;
	}

	private static string FirstCoinDiff(int[] a, int[] b)
	{
		for (int k = 0; k < a.Length; k++)
			if (a[k] != b[k]) return "coin slot " + (InvFirst + k / 2) + (k % 2 == 0 ? " type " : " stack ") + "managed " + a[k] + " native " + b[k];
		return null;
	}

	internal static void Run(Player p)
	{
		if (PortDiagEnv.Get("CHEST_BUTTON_BATTERY") == "0") { Console.WriteLine("[CHEST-BUTTON-BATTERY] off (CHEST_BUTTON_BATTERY=0)"); return; }
		string codec = ChestButtonCommand.SelfTest();
		Console.WriteLine("[CHEST-BUTTON-CODEC] " + (codec == null ? "ok: round trip 0-4, unknown ids 5/9/-1/100 rejected, reserved words rejected, other kind rejected, channel limit 4" : "FAILED: " + codec));
		if (!ChestBridge.On) { Console.WriteLine("[CHEST-BUTTON-BATTERY] off: the chest store is off"); return; }
		int world = -1;
		for (int i = 0; i < Main.chest.Length && world < 0; i++)
			if (Main.chest[i] != null && Main.chest[i].item != null && Main.chest[i].item.Length >= 40) world = i;
		if (world < 0) { Console.WriteLine("[CHEST-BUTTON-BATTERY] no world chest with 40 rows: not run"); return; }

		Item[] savedInv = DeepItems(p.inventory);
		Item[] savedWorld = (Item[])Main.chest[world].item.Clone();
		Item[] savedBank = (Item[])p.bank.item.Clone(), savedBank2 = (Item[])p.bank2.item.Clone(), savedBank3 = (Item[])p.bank3.item.Clone(), savedBank4 = (Item[])p.bank4.item.Clone();
		int savedChest = p.chest, savedMy = Main.myPlayer;
		Main.myPlayer = p.whoAmI;
		int entry = PlayerEntry.ChestButton;
		int states = 0, native = 0, declined = 0, managedOnly = 0, failed = 0, mismatches = 0, effMismatches = 0, effCompared = 0;
		int[] catStates = new int[3], catNative = new int[3], catDeclined = new int[3], catFailed = new int[3], catMismatch = new int[3];
		int catManaged = 0;
		try
		{
			foreach (CState s in States(world))
			{
				states++;
				int cat = s.Category;
				catStates[cat]++;
				// Arm A: vanilla.
				Setup(p, s, world);
				Item[] invPre = DeepItems(p.inventory);
				ResetCoins();
				if (s.Button == Sort) ItemSorting.SortChest();
				else if (s.Button == Deposit) ChestUI.DepositAll();
				else if (s.Button == Quick) ChestUI.QuickStack();
				int[] ea = ReadCoins();
				byte[] ma = Snapshot(p, world);
				// Arm B: the wrapper on the same state (the inventory back to the state before arm A).
				Setup(p, s, world);
				RestoreItems(p.inventory, invPre);
				ResetCoins();
				long n0 = PlayerBridge.NativeCalls(entry), d0 = PlayerBridge.DeclinedCalls(entry), f0 = PlayerBridge.Failures(entry);
				int managedRuns = 0;
				bool handled = PlayerBridge.RunChestButton(p, s.Button, () =>
				{
					managedRuns++;
					if (s.Button == Sort) ItemSorting.SortChest();
					else if (s.Button == Deposit) ChestUI.DepositAll();
					else if (s.Button == Quick) ChestUI.QuickStack();
				});
				long dn = PlayerBridge.NativeCalls(entry) - n0, dd = PlayerBridge.DeclinedCalls(entry) - d0, df = PlayerBridge.Failures(entry) - f0;
				int[] eb = ReadCoins();
				byte[] mb = Snapshot(p, world);
				native += (int)dn; declined += (int)dd; failed += (int)df;
				catNative[cat] += (int)dn; catDeclined[cat] += (int)dd; catFailed[cat] += (int)df;
				if (dn == 0 && dd == 0 && managedRuns == 1) { managedOnly++; catManaged++; }
				string where = null;
				if (df != 0) where = "native failed";
				else if (s.Native && !(handled && dn == 1 && dd == 0 && managedRuns == 0)) where = "expected native, handled " + handled + " native " + dn + " declined " + dd + " managed " + managedRuns;
				else if (!s.Native && !(!handled && dn == 0 && dd == 1 && managedRuns == 1)) where = "expected decline, handled " + handled + " native " + dn + " declined " + dd + " managed " + managedRuns;
				if (where == null)
				{
					string diff = FirstDiff(ma, mb);
					if (diff != null) where = "container bytes " + diff;
				}
				effCompared += CoinsForced(ea);
				string coinDiff = FirstCoinDiff(ea, eb);
				if (coinDiff != null) { effMismatches++; if (where == null) where = "coin effect " + coinDiff; }
				if (where != null)
				{
					mismatches++;
					catMismatch[cat]++;
					Console.WriteLine("[CHEST-BUTTON-BATTERY] MISMATCH " + s.Name + ": " + where);
				}
			}
		}
		finally
		{
			Item[] wa = Main.chest[world].item;
			for (int i = 0; i < wa.Length; i++) wa[i] = savedWorld[i];
			Item[][] banks = { p.bank.item, p.bank2.item, p.bank3.item, p.bank4.item };
			Item[][] saved = { savedBank, savedBank2, savedBank3, savedBank4 };
			for (int k = 0; k < 4; k++) for (int i = 0; i < banks[k].Length; i++) banks[k][i] = saved[k][i];
			RestoreItems(p.inventory, savedInv);
			p.chest = savedChest;
			ChestBridge.BeforeNative();
			Main.myPlayer = savedMy;
		}
		Console.WriteLine("[CHEST-BUTTON-BATTERY] sort (button 4) states " + catStates[0] + ", native " + catNative[0] + ", failed " + catFailed[0] + ", mismatches " + catMismatch[0]);
		Console.WriteLine("[CHEST-BUTTON-BATTERY] buttons 1-2 (DepositAll, QuickStack, E-b) states " + catStates[1] + ", native " + catNative[1] + ", declined " + catDeclined[1] + ", failed " + catFailed[1] + ", mismatches " + catMismatch[1]);
		Console.WriteLine("[CHEST-BUTTON-BATTERY] buttons 0, 3 and unknown ids states " + catStates[2] + ", declined " + catDeclined[2] + ", failed " + catFailed[2] + ", mismatches " + catMismatch[2]);
		Console.WriteLine("[CHEST-BUTTON-BATTERY] states " + states + ", native " + native + ", declined " + declined + ", managed-only " + managedOnly + ", failed " + failed + ", mismatches " + mismatches + ", effect mismatches " + effMismatches + ", effects compared " + effCompared);
	}
}
