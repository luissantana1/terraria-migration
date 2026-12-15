using System;
using System.Collections.Generic;
using Terraria.ID;
using Terraria.UI;

namespace Terraria.PortDiag;

// Plan 70 8d2e E-a: the chest button battery (kind G, command kind 8, entry 902; decision 43). Button 4 (Sort) is the native entry
// that runs vanilla `ItemSorting.SortChest` as host CALL op 9; buttons 0 to 3 and unknown ids must decline before any write.
// Each state is built twice on the census player (acting as the local player, with the chest open): arm A is vanilla (the managed
// `ItemSorting.SortChest()` for button 4; nothing for the declined ids), arm B is `PlayerSlotCalls.RunChestButton` on the same
// state. Compared: the owner's inventory and the bytes of every container (the world chest and the four banks; presence and
// each `ItemRecord` byte). Expected: sort states native (one entry run, no decline, no managed run) and equal; declined states
// with one decline and one managed run, and no bytes changed. Prints `[CHEST-BUTTON-CODEC]` (the wire format round trip),
// `[CHEST-BUTTON-BATTERY] sort ...`, `[CHEST-BUTTON-BATTERY] buttons 0-3 and unknown ...`, the mismatch lines and the total line
// `[CHEST-BUTTON-BATTERY] states N, native N, declined N, managed-only N, failed N, mismatches N`.
// Switches: `CHEST_BUTTON_BATTERY=0` skips it; `CHEST_BUTTON_NEG=1` (in PlayerSlotCalls.AfterChestButton) must make it fail.
internal static unsafe class ChestButtonBattery
{
	private const int Sort = ChestButtonCommand.Sort;

	private enum Mix { Mixed, Empty, Full, Favourites, Coins, Ammo }

	private sealed class CState
	{
		internal string Name;
		internal int Chest, Button;
		internal Mix Rows;
		internal bool Declined => Button != Sort;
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
		}
	}

	private static List<CState> States(int world)
	{
		var l = new List<CState>();
		int[] chests = { world, -2, -3, -4, -5 };
		string[] names = { "world chest", "piggy bank", "safe", "defender's forge", "void vault" };
		for (int c = 0; c < chests.Length; c++)
			foreach (Mix m in Enum.GetValues(typeof(Mix)))
				l.Add(new CState { Name = "sort " + names[c] + " " + m, Chest = chests[c], Button = Sort, Rows = m });
		l.Add(new CState { Name = "sort with nothing open", Chest = -1, Button = Sort, Rows = Mix.Mixed });
		foreach (int b in new[] { ChestButtonCommand.LootAll, ChestButtonCommand.DepositAll, ChestButtonCommand.QuickStack, ChestButtonCommand.Restock })
		{
			l.Add(new CState { Name = "button " + b + " on the world chest (declined)", Chest = world, Button = b, Rows = Mix.Mixed });
			l.Add(new CState { Name = "button " + b + " on the void vault (declined)", Chest = -5, Button = b, Rows = Mix.Mixed });
		}
		foreach (int b in new[] { 5, 9, -1 })
			l.Add(new CState { Name = "unknown id " + b + " on the world chest (declined)", Chest = world, Button = b, Rows = Mix.Mixed });
		return l;
	}

	/// The open container (`chest`) gets the state's rows; the other containers get the mixed rows, so both arms start equal.
	private static void Setup(Player p, CState s, int world)
	{
		foreach (Item[] other in new[] { Main.chest[world].item, p.bank.item, p.bank2.item, p.bank3.item, p.bank4.item }) Fill(other, Mix.Mixed);
		p.chest = s.Chest;
		Item[] target = s.Chest == -1 ? Main.chest[world].item : s.Chest >= 0 ? Main.chest[s.Chest].item : p.GetCurrentContainer().item;
		Fill(target, s.Rows);
		ChestBridge.BeforeNative();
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

		Item[] savedInv = (Item[])p.inventory.Clone();
		Item[] savedWorld = (Item[])Main.chest[world].item.Clone();
		Item[] savedBank = (Item[])p.bank.item.Clone(), savedBank2 = (Item[])p.bank2.item.Clone(), savedBank3 = (Item[])p.bank3.item.Clone(), savedBank4 = (Item[])p.bank4.item.Clone();
		int savedChest = p.chest, savedMy = Main.myPlayer;
		Main.myPlayer = p.whoAmI;
		int entry = PlayerEntry.ChestButton;
		int states = 0, native = 0, declined = 0, managedOnly = 0, failed = 0, mismatches = 0;
		int sortStates = 0, sortNative = 0, sortFailed = 0, sortMismatch = 0;
		int otherStates = 0, otherDeclined = 0, otherFailed = 0, otherMismatch = 0;
		try
		{
			foreach (CState s in States(world))
			{
				states++;
				bool isSort = !s.Declined;
				if (isSort) sortStates++; else otherStates++;
				// Arm A: vanilla. Button 4 is the managed sort; the declined ids run no managed write in this arm.
				Setup(p, s, world);
				if (isSort) ItemSorting.SortChest();
				byte[] ma = Snapshot(p, world);
				// Arm B: the wrapper on the same state.
				Setup(p, s, world);
				long n0 = PlayerBridge.NativeCalls(entry), d0 = PlayerBridge.DeclinedCalls(entry), f0 = PlayerBridge.Failures(entry);
				int managedRuns = 0;
				bool handled = PlayerBridge.RunChestButton(p, s.Button, () => { managedRuns++; if (isSort) ItemSorting.SortChest(); });
				long dn = PlayerBridge.NativeCalls(entry) - n0, dd = PlayerBridge.DeclinedCalls(entry) - d0, df = PlayerBridge.Failures(entry) - f0;
				byte[] mb = Snapshot(p, world);
				native += (int)dn; declined += (int)dd; failed += (int)df;
				if (dn == 0 && dd == 0 && managedRuns == 1) managedOnly++;
				if (isSort) { sortNative += (int)dn; sortFailed += (int)df; } else { otherDeclined += (int)dd; otherFailed += (int)df; }
				string where = null;
				if (df != 0) where = "native failed";
				else if (isSort && !(handled && dn == 1 && dd == 0 && managedRuns == 0)) where = "expected native, handled " + handled + " native " + dn + " declined " + dd + " managed " + managedRuns;
				else if (!isSort && !(!handled && dn == 0 && dd == 1 && managedRuns == 1)) where = "expected decline, handled " + handled + " native " + dn + " declined " + dd + " managed " + managedRuns;
				if (where == null)
				{
					string diff = FirstDiff(ma, mb);
					if (diff != null) where = "container bytes " + diff;
				}
				if (where != null)
				{
					mismatches++;
					if (isSort) sortMismatch++; else otherMismatch++;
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
			for (int i = 0; i < p.inventory.Length; i++) p.inventory[i] = savedInv[i];
			p.chest = savedChest;
			ChestBridge.BeforeNative();
			Main.myPlayer = savedMy;
		}
		Console.WriteLine("[CHEST-BUTTON-BATTERY] sort (button 4) states " + sortStates + ", native " + sortNative + ", failed " + sortFailed + ", mismatches " + sortMismatch);
		Console.WriteLine("[CHEST-BUTTON-BATTERY] buttons 0-3 and unknown ids states " + otherStates + ", declined " + otherDeclined + ", failed " + otherFailed + ", mismatches " + otherMismatch);
		Console.WriteLine("[CHEST-BUTTON-BATTERY] states " + states + ", native " + native + ", declined " + declined + ", managed-only " + managedOnly + ", failed " + failed + ", mismatches " + mismatches);
	}
}
