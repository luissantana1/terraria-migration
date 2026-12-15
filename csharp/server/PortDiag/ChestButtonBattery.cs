using System;
using System.Collections.Generic;
using System.Reflection;
using Terraria.ID;
using Terraria.UI;

namespace Terraria.PortDiag;

// Plan 70 8d2e E-a to E-d: the chest button battery (kind G, command kind 8, entry 902; decision 43). Button 4 (Sort) is the native
// entry; since E2-3 (decision 47) the native sort completes only with no effect to route (no sortable row), and any other sort runs
// vanilla `ItemSorting.SortChest` as host CALL op 9 (glow has no route). Buttons 1 (DepositAll) and 2 (QuickStack) are native (E-b); MoveCoins
// is native since E-d (the coin states, category 5: DepositAll always, QuickStack on the banks), so the only declines left for them are
// netMode 1 and nothing open. Buttons 0 (LootAll) and 3 (Restock) are native since E-c (neither vanilla body calls MoveCoins) except with
// nothing open (-1) and a stale `IsVoidVaultEnabled` bit (the wrapper runs managed); unknown ids decline before any write.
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
	private const int Deposit = ChestButtonCommand.DepositAll, Quick = ChestButtonCommand.QuickStack, LootAll = ChestButtonCommand.LootAll, Restock = ChestButtonCommand.Restock;
	private const int InvFirst = 10, InvEnd = 50, InvQuickEnd = 54;

	// The E-d coin mixes come last: the sort states iterate the mixes below `CoinsOnly` only (the sort count stays 31).
	private enum Mix { Mixed, Empty, Full, Favourites, Coins, Ammo, Clean, Restock, CoinsOnly, CoinsCarry, CoinsPlatinum, CoinsFull }

	private enum InvMix { None, Stacks, Favourites, NoStack, Empty, Ammo, LootEmpty, LootPartial, LootFull, LootCoins, LootAmmo, LootBag, RestockMix, RestockFav, RestockAmmo, RestockFull, CoinsA }

	private sealed class CState
	{
		internal string Name;
		internal int Chest, Button;
		internal Mix Rows;
		internal InvMix Inv;
		internal bool Native;
		/// E-c: the managed-only expectation (the wrapper's stale void bit guard): not native, not declined, one managed run.
		internal bool Guard;
		/// E-c: the void bit the state sets (`IsVoidVaultEnabled`); null means HasItem(4131), the value the player update gives.
		internal bool? StaleBit;
		/// E-d: a coin state (MoveCoins runs: a coin mix in the target, or the coin inventory).
		internal bool IsCoin => Rows >= Mix.CoinsOnly || Inv == InvMix.CoinsA;
		internal int Category => Button == Sort ? 0 : (Button == Deposit || Button == Quick) ? (IsCoin ? 5 : 1) : Button == LootAll ? 2 : Button == Restock ? 3 : 4;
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
			case Mix.Restock:
				arr[0] = It(ItemID.Wood, 50); arr[1] = It(ItemID.DirtBlock, 10); arr[2] = It(ItemID.IronBar, 20); arr[3] = It(ItemID.WoodenArrow, 200);
				arr[4] = It(ItemID.MusketBall, 30); arr[5] = It(ItemID.Wood, 5); arr[5].prefix = 1; arr[6] = It(ItemID.CopperCoin, 10);
				arr[7] = It(ItemID.CopperHelmet, 1); arr[8] = It(ItemID.Wood, 999); arr[9] = It(ItemID.Wood, 7, fav: true); arr[10] = It(ItemID.WoodenArrow, 60);
				break;
			case Mix.Clean:
				// No coin: the rows DepositAll and QuickStack merge into and fill (partial stacks, a favourite, a full stack, a helmet).
				arr[0] = It(ItemID.Wood, 20); arr[1] = It(ItemID.DirtBlock, 5); arr[2] = It(ItemID.DirtBlock, 1, fav: true);
				arr[3] = It(ItemID.IronBar, 7); arr[5] = It(ItemID.DirtBlock, 999); arr[7] = It(ItemID.WoodenArrow, 100);
				arr[8] = It(ItemID.CopperHelmet, 1); arr[9] = It(ItemID.Wood, 1);
				break;
			// E-d (MoveCoins): a favourited copper stack, silver and gold, no item but the favourite's neighbours.
			case Mix.CoinsOnly:
				arr[0] = It(ItemID.CopperCoin, 40, fav: true); arr[3] = It(ItemID.SilverCoin, 3); arr[6] = It(ItemID.GoldCoin, 1);
				break;
			// E-d: coins that carry (three copper stacks and a silver make 3 silver 1 copper per the normalisation), with items among them.
			case Mix.CoinsCarry:
				arr[0] = It(ItemID.CopperCoin, 99); arr[1] = It(ItemID.CopperCoin, 99); arr[2] = It(ItemID.CopperCoin, 99);
				arr[3] = It(ItemID.SilverCoin, 1); arr[5] = It(ItemID.Wood, 20); arr[7] = It(ItemID.DirtBlock, 5);
				break;
			// E-d: platinum over the item default maxStack (9999 per slot), a platinum stack that is not full, and a gold coin.
			case Mix.CoinsPlatinum:
				arr[0] = It(ItemID.PlatinumCoin, 9999); arr[1] = It(ItemID.PlatinumCoin, 9999); arr[4] = It(ItemID.PlatinumCoin, 5); arr[5] = It(ItemID.GoldCoin, 1);
				break;
			// E-d: a full container of copper (every row), so the first loop empties all of it and the carry fills row 0 with silver.
			case Mix.CoinsFull:
				for (int i = 0; i < arr.Length; i++) arr[i] = It(ItemID.CopperCoin, 100);
				break;
		}
	}

	/// The owner's inventory rows 10..53 (the rows DepositAll and QuickStack visit). `None` leaves the inventory as it is.
	private static void FillInv(Item[] inv, InvMix m)
	{
		if (m == InvMix.None) return;
		if (m == InvMix.CoinsA) { FillInvCoins(inv); return; }
		if (m >= InvMix.LootEmpty) { FillInvEc(inv, m); return; }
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

	/// E-c: LootAll and Restock read every row 0..57 (GetItem scans the main slots, the coin slots and the ammo slots), so these mixes clear them all.
	private static void FillInvEc(Item[] inv, InvMix m)
	{
		for (int i = 0; i < 59; i++) inv[i] = new Item();
		switch (m)
		{
			case InvMix.LootEmpty:
				break;
			case InvMix.LootPartial:
				inv[0] = It(ItemID.Wood, 990); inv[1] = It(ItemID.DirtBlock, 5); inv[10] = It(ItemID.IronBar, 7); inv[11] = It(ItemID.Wood, 20); inv[12] = It(ItemID.CopperHelmet, 1);
				inv[13] = It(ItemID.Wood, 999, fav: true); inv[14] = It(ItemID.DirtBlock, 998); inv[20] = It(ItemID.Wood, 4);
				break;
			case InvMix.LootFull:
				for (int i = 0; i < 50; i++) inv[i] = It(ItemID.CopperHelmet, 1);
				break;
			case InvMix.LootCoins:
				inv[50] = It(ItemID.CopperCoin, 90); inv[51] = It(ItemID.SilverCoin, 99); inv[52] = It(ItemID.GoldCoin, 5); inv[10] = It(ItemID.CopperCoin, 3); inv[11] = It(ItemID.Wood, 3);
				break;
			case InvMix.LootAmmo:
				inv[54] = It(ItemID.WoodenArrow, 100); inv[55] = It(ItemID.MusketBall, 990); inv[10] = It(ItemID.WoodenArrow, 5); inv[11] = It(ItemID.Wood, 3);
				break;
			case InvMix.LootBag:
				// The void bag in a full inventory: the world chest's rows that do not fit go to the void vault (its rows are the mixed ones).
				for (int i = 0; i < 50; i++) inv[i] = It(ItemID.CopperHelmet, 1);
				inv[49] = It(4131, 1);
				break;
			case InvMix.RestockMix:
				inv[10] = It(ItemID.Wood, 20); inv[11] = It(ItemID.DirtBlock, 5); inv[12] = It(ItemID.Wood, 999); inv[14] = It(ItemID.IronBar, 7);
				inv[15] = It(ItemID.Wood, 3, fav: true); inv[16] = It(ItemID.CopperHelmet, 1); inv[54] = It(ItemID.WoodenArrow, 100); inv[56] = It(ItemID.MusketBall, 10);
				inv[17] = It(ItemID.CopperCoin, 5);
				break;
			case InvMix.RestockFav:
				inv[10] = It(ItemID.Wood, 20, fav: true); inv[11] = It(ItemID.IronBar, 7, fav: true); inv[12] = It(ItemID.DirtBlock, 5, fav: true); inv[13] = It(ItemID.WoodenArrow, 5, fav: true);
				break;
			case InvMix.RestockAmmo:
				inv[10] = It(ItemID.WoodenArrow, 5); inv[11] = It(ItemID.MusketBall, 5); inv[54] = It(ItemID.WoodenArrow, 900);
				break;
			case InvMix.RestockFull:
				// Every main slot holds a partial stack of one of three types, no empty row: only the merge path runs.
				for (int i = 0; i < 50; i++) inv[i] = i % 3 == 0 ? It(ItemID.Wood, 10 + i) : i % 3 == 1 ? It(ItemID.DirtBlock, 10 + i) : It(ItemID.IronBar, 3 + i);
				break;
		}
	}

	/// E-d: the coins in the owner's rows 0..58: copper 3 (row 10) and a favourited copper 99 (row 12), silver 50 (13), the coin slots 50-53
	/// (copper 90, silver 99, gold 5, platinum 1), and a wood (11). The favourite is not moved by MoveCoins; the coin slots are.
	private static void FillInvCoins(Item[] inv)
	{
		for (int i = 0; i < 59; i++) inv[i] = new Item();
		inv[10] = It(ItemID.CopperCoin, 3); inv[11] = It(ItemID.Wood, 3); inv[12] = It(ItemID.CopperCoin, 99, fav: true);
		inv[13] = It(ItemID.SilverCoin, 50); inv[50] = It(ItemID.CopperCoin, 90); inv[51] = It(ItemID.SilverCoin, 99);
		inv[52] = It(ItemID.GoldCoin, 5); inv[53] = It(ItemID.PlatinumCoin, 1);
	}

	private static void AddEc(List<CState> l, string verb, string where, int chest, int button, Mix rows, InvMix inv, bool native = true)
	{
		l.Add(new CState { Name = verb + " " + where + " " + rows + " " + inv, Chest = chest, Button = button, Rows = rows, Inv = inv, Native = native && chest != -1 });
	}

	private static List<CState> States(int world)
	{
		var l = new List<CState>();
		int[] chests = { world, -2, -3, -4, -5 };
		string[] names = { "world chest", "piggy bank", "safe", "defender's forge", "void vault" };
		for (int c = 0; c < chests.Length; c++)
			foreach (Mix m in Enum.GetValues(typeof(Mix)))
				if (m != Mix.Clean && m != Mix.Restock && m < Mix.CoinsOnly) l.Add(new CState { Name = "sort " + names[c] + " " + m, Chest = chests[c], Button = Sort, Rows = m, Native = true });
		l.Add(new CState { Name = "sort with nothing open", Chest = -1, Button = Sort, Rows = Mix.Mixed, Native = true });
		// Plan 70 8d2e E-c: LootAll (button 0), native in every container with something open; the coin rows are native too (no MoveCoins).
		for (int c = 0; c < chests.Length; c++)
		{
			AddEc(l, "loot all", names[c], chests[c], LootAll, Mix.Mixed, InvMix.LootPartial);
			AddEc(l, "loot all", names[c], chests[c], LootAll, Mix.Empty, InvMix.LootEmpty);
			AddEc(l, "loot all", names[c], chests[c], LootAll, Mix.Full, InvMix.LootEmpty);
			AddEc(l, "loot all", names[c], chests[c], LootAll, Mix.Full, InvMix.LootFull);
			AddEc(l, "loot all", names[c], chests[c], LootAll, Mix.Favourites, InvMix.LootPartial);
			AddEc(l, "loot all", names[c], chests[c], LootAll, Mix.Coins, InvMix.LootCoins);
			AddEc(l, "loot all", names[c], chests[c], LootAll, Mix.Ammo, InvMix.LootAmmo);
			AddEc(l, "loot all", names[c], chests[c], LootAll, Mix.Mixed, InvMix.LootFull);
			AddEc(l, "loot all", names[c], chests[c], LootAll, Mix.Full, InvMix.LootBag);
		}
		AddEc(l, "loot all", "nothing open (piggy bank, declined)", -1, LootAll, Mix.Mixed, InvMix.LootPartial);
		l.Add(new CState { Name = "loot all world chest Full LootBag with a stale void bit (managed)", Chest = world, Button = LootAll, Rows = Mix.Full, Inv = InvMix.LootBag, Guard = true, StaleBit = false });
		// Plan 70 8d2e E-c: Restock (button 3).
		for (int c = 0; c < chests.Length; c++)
		{
			AddEc(l, "restock", names[c], chests[c], Restock, Mix.Restock, InvMix.RestockMix);
			AddEc(l, "restock", names[c], chests[c], Restock, Mix.Restock, InvMix.LootEmpty);
			AddEc(l, "restock", names[c], chests[c], Restock, Mix.Restock, InvMix.RestockFull);
			AddEc(l, "restock", names[c], chests[c], Restock, Mix.Restock, InvMix.RestockFav);
			AddEc(l, "restock", names[c], chests[c], Restock, Mix.Restock, InvMix.RestockAmmo);
			AddEc(l, "restock", names[c], chests[c], Restock, Mix.Empty, InvMix.RestockMix);
			AddEc(l, "restock", names[c], chests[c], Restock, Mix.Full, InvMix.RestockMix);
			AddEc(l, "restock", names[c], chests[c], Restock, Mix.Coins, InvMix.RestockMix);
			AddEc(l, "restock", names[c], chests[c], Restock, Mix.Ammo, InvMix.RestockAmmo);
		}
		AddEc(l, "restock", "nothing open (piggy bank, declined)", -1, Restock, Mix.Mixed, InvMix.RestockMix);
		foreach (int b in new[] { 5, 9, -1 })
			l.Add(new CState { Name = "unknown id " + b + " on the world chest (declined)", Chest = world, Button = b, Rows = Mix.Mixed });
		// Plan 70 8d2e E-b: DepositAll and QuickStack (the coin mixes are E-d, below). The nothing-open state is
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
		// Plan 70 8d2e E-d: DepositAll and QuickStack with coins (MoveCoins), 45 states: the coin mixes in each container, with the coin
		// inventory (favourite copper, silver, gold, platinum in the coin slots), and an empty container with the coins in the inventory.
		for (int c = 0; c < chests.Length; c++)
		{
			AddCoin(l, "deposit all", names[c], chests[c], Deposit, Mix.CoinsOnly, InvMix.CoinsA);
			AddCoin(l, "deposit all", names[c], chests[c], Deposit, Mix.CoinsCarry, InvMix.CoinsA);
			AddCoin(l, "deposit all", names[c], chests[c], Deposit, Mix.CoinsPlatinum, InvMix.CoinsA);
			AddCoin(l, "deposit all", names[c], chests[c], Deposit, Mix.CoinsFull, InvMix.CoinsA);
			AddCoin(l, "deposit all", names[c], chests[c], Deposit, Mix.Empty, InvMix.CoinsA);
			AddCoin(l, "quick stack", names[c], chests[c], Quick, Mix.CoinsOnly, InvMix.CoinsA);
			AddCoin(l, "quick stack", names[c], chests[c], Quick, Mix.CoinsCarry, InvMix.CoinsA);
			AddCoin(l, "quick stack", names[c], chests[c], Quick, Mix.CoinsPlatinum, InvMix.CoinsA);
			AddCoin(l, "quick stack", names[c], chests[c], Quick, Mix.CoinsFull, InvMix.CoinsA);
		}
		return l;
	}

	/// One E-b state: native in every container with something open (E-d made MoveCoins native, so a coin no longer declines). A state
	/// with nothing open is a decline (vanilla has no container there).
	private static void Add(List<CState> l, string verb, string where, int chest, int button, Mix rows, InvMix inv)
	{
		// E-d: MoveCoins is native, so a coin in the target no longer declines; only nothing open declines.
		l.Add(new CState { Name = verb + " " + where + " " + rows + " " + inv, Chest = chest, Button = button, Rows = rows, Inv = inv, Native = chest != -1 });
	}

	/// E-d: a coin state (category 5). Native in every container with something open: MoveCoins runs for DepositAll, and for
	/// QuickStack on the banks (a world chest has no MoveCoins; its coin rows are left alone and must stay so).
	private static void AddCoin(List<CState> l, string verb, string where, int chest, int button, Mix rows, InvMix inv)
	{
		l.Add(new CState { Name = verb + " " + where + " " + rows + " " + inv, Chest = chest, Button = button, Rows = rows, Inv = inv, Native = chest != -1 });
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
		SyncVoidBit(p, s);
		ChestBridge.BeforeNative();
	}

	/// `IsVoidVaultEnabled` as the player update leaves it (`HasItem(4131)`), or the state's stale value.
	private static void SyncVoidBit(Player p, CState s) { p.IsVoidVaultEnabled = s.StaleBit ?? p.HasItem(4131); }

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
	private static readonly FieldInfo CoinChest = typeof(CoinSlot).GetField("ChestEntries", BindingFlags.NonPublic | BindingFlags.Static);
	private const int ChestCoinSlots = 40;
	private const int CoinSentinel = -7;

	private static void ResetCoins()
	{
		Item sent = new Item();
		sent.type = CoinSentinel;
		sent.stack = CoinSentinel;
		for (int s = InvFirst; s < InvEnd; s++) CoinSlot.ForceSlotState(s, 0, sent);
		for (int s = 0; s < ChestCoinSlots; s++) CoinSlot.ForceSlotState(s, 3, sent);
	}

	/// The (Type, Stack) of the coin slots 10..49 (the sentinel where nothing was forced).
	private static int[] ReadCoins()
	{
		var arr = (Array)CoinInventory.GetValue(null);
		var carr = (Array)CoinChest.GetValue(null);
		int invLen = (InvEnd - InvFirst) * 2;
		var v = new int[invLen + ChestCoinSlots * 2];
		for (int s = InvFirst; s < InvEnd; s++)
		{
			object e = arr.GetValue(s);
			v[(s - InvFirst) * 2] = (int)e.GetType().GetField("Type").GetValue(e);
			v[(s - InvFirst) * 2 + 1] = (int)e.GetType().GetField("Stack").GetValue(e);
		}
		for (int s = 0; s < ChestCoinSlots; s++)
		{
			object e = carr.GetValue(s);
			v[invLen + s * 2] = (int)e.GetType().GetField("Type").GetValue(e);
			v[invLen + s * 2 + 1] = (int)e.GetType().GetField("Stack").GetValue(e);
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
			if (a[k] != b[k]) return (k < (InvEnd - InvFirst) * 2 ? "coin slot " + (InvFirst + k / 2) : "chest coin slot " + ((k - (InvEnd - InvFirst) * 2) / 2)) + (k % 2 == 0 ? " type " : " stack ") + "managed " + a[k] + " native " + b[k];
		return null;
	}

	private static void RunVanilla(int button)
	{
		if (button == Sort) ItemSorting.SortChest();
		else if (button == Deposit) ChestUI.DepositAll();
		else if (button == Quick) ChestUI.QuickStack();
		else if (button == LootAll) ChestUI.LootAll();
		else if (button == Restock) ChestUI.Restock();
	}

	private static bool SameInts(int[] a, int[] b)
	{
		if (a.Length != b.Length) return false;
		for (int i = 0; i < a.Length; i++) if (a[i] != b[i]) return false;
		return true;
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
		int[] catStates = new int[6], catNative = new int[6], catDeclined = new int[6], catFailed = new int[6], catMismatch = new int[6], catManagedOnly = new int[6];
		int catManaged = 0;
		// Plan 70 8d2e E2-3: the sort states. The native sort completes only when it routes no effect; glow has no route, and
		// vanilla SortChest glows every placed item, so a container with a sortable item runs the host sort (CALL op 9).
		int sortComputed = 0, sortHost = 0;
		var picks = new List<int>();
		Terraria.GameContent.Achievements.AchievementsHelper.ItemPickupEvent onPick = (pl, type, stack) => { picks.Add(type); picks.Add(stack); };
		Terraria.GameContent.Achievements.AchievementsHelper.OnItemPickup += onPick;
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
				picks.Clear();
				RunVanilla(s.Button);
				int[] ea = ReadCoins();
				int[] pa = picks.ToArray();
				byte[] ma = Snapshot(p, world);
				// Arm B: the wrapper on the same state (the inventory back to the state before arm A).
				Setup(p, s, world);
				RestoreItems(p.inventory, invPre);
				SyncVoidBit(p, s);
				ResetCoins();
				picks.Clear();
				long n0 = PlayerBridge.NativeCalls(entry), d0 = PlayerBridge.DeclinedCalls(entry), f0 = PlayerBridge.Failures(entry);
				// The expected route of a sort: the host sort when the container has a sortable (stack, type, not favourite) row.
				bool expectHost = false;
				if (s.Button == Sort && s.Chest != -1)
				{
					Item[] box = s.Chest >= 0 ? Main.chest[s.Chest].item : p.GetCurrentContainer().item;
					foreach (Item it in box) if (it != null && it.stack != 0 && it.type != 0 && !it.favorited) { expectHost = true; break; }
				}
				long host0 = ItemSortBridge.HostRuns;
				int managedRuns = 0;
				bool handled = PlayerBridge.RunChestButton(p, s.Button, () =>
				{
					managedRuns++;
					RunVanilla(s.Button);
				});
				long dn = PlayerBridge.NativeCalls(entry) - n0, dd = PlayerBridge.DeclinedCalls(entry) - d0, df = PlayerBridge.Failures(entry) - f0;
				long hostRuns = ItemSortBridge.HostRuns - host0;
				if (s.Button == Sort) { if (hostRuns > 0) sortHost++; else sortComputed++; }
				int[] eb = ReadCoins();
				int[] pb = picks.ToArray();
				byte[] mb = Snapshot(p, world);
				native += (int)dn; declined += (int)dd; failed += (int)df;
				catNative[cat] += (int)dn; catDeclined[cat] += (int)dd; catFailed[cat] += (int)df;
				if (dn == 0 && dd == 0 && managedRuns == 1) { managedOnly++; catManaged++; catManagedOnly[cat]++; }
				string where = null;
				if (df != 0) where = "native failed";
				else if (s.Guard && !(!handled && dn == 0 && dd == 0 && managedRuns == 1)) where = "expected the stale-bit guard (managed only), handled " + handled + " native " + dn + " declined " + dd + " managed " + managedRuns;
				else if (s.Native && !(handled && dn == 1 && dd == 0 && managedRuns == 0)) where = "expected native, handled " + handled + " native " + dn + " declined " + dd + " managed " + managedRuns;
				else if (s.Button == Sort && hostRuns != (expectHost ? 1 : 0)) where = "expected " + (expectHost ? "the host sort (glow)" : "the native sort (no sortable row)") + ", host runs " + hostRuns;
				else if (!s.Native && !s.Guard && !(!handled && dn == 0 && dd == 1 && managedRuns == 1)) where = "expected decline, handled " + handled + " native " + dn + " declined " + dd + " managed " + managedRuns;
				if (where == null)
				{
					string diff = FirstDiff(ma, mb);
					if (diff != null) where = "container bytes " + diff;
				}
				effCompared += CoinsForced(ea) + pa.Length / 2;
				if (where == null && !SameInts(pa, pb)) { effMismatches++; where = "pickup notifies managed [" + string.Join(",", pa) + "] native [" + string.Join(",", pb) + "]"; }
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
			Terraria.GameContent.Achievements.AchievementsHelper.OnItemPickup -= onPick;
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
		Console.WriteLine("[CHEST-BUTTON-BATTERY] sort (button 4, E2-3) states " + catStates[0] + ", native entry " + catNative[0] + ", native-computed " + sortComputed + ", host sort (glow) " + sortHost + ", failed " + catFailed[0] + ", mismatches " + catMismatch[0]);
		Console.WriteLine("[CHEST-BUTTON-BATTERY] buttons 1-2 (DepositAll, QuickStack, E-b) states " + catStates[1] + ", native " + catNative[1] + ", declined " + catDeclined[1] + ", failed " + catFailed[1] + ", mismatches " + catMismatch[1]);
		Console.WriteLine("[CHEST-BUTTON-BATTERY] button 0 (LootAll, E-c) states " + catStates[2] + ", native " + catNative[2] + ", declined " + catDeclined[2] + ", managed-only " + catManagedOnly[2] + ", failed " + catFailed[2] + ", mismatches " + catMismatch[2]);
		Console.WriteLine("[CHEST-BUTTON-BATTERY] button 3 (Restock, E-c) states " + catStates[3] + ", native " + catNative[3] + ", declined " + catDeclined[3] + ", managed-only " + catManagedOnly[3] + ", failed " + catFailed[3] + ", mismatches " + catMismatch[3]);
		Console.WriteLine("[CHEST-BUTTON-BATTERY] coins (DepositAll, QuickStack, MoveCoins, E-d) states " + catStates[5] + ", native " + catNative[5] + ", declined " + catDeclined[5] + ", failed " + catFailed[5] + ", mismatches " + catMismatch[5]);
		Console.WriteLine("[CHEST-BUTTON-BATTERY] unknown ids states " + catStates[4] + ", declined " + catDeclined[4] + ", failed " + catFailed[4] + ", mismatches " + catMismatch[4]);
		Console.WriteLine("[CHEST-BUTTON-BATTERY] states " + states + ", native " + native + ", declined " + declined + ", managed-only " + managedOnly + ", failed " + failed + ", mismatches " + mismatches + ", effect mismatches " + effMismatches + ", effects compared " + effCompared);
	}
}
