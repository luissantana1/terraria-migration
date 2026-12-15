using System;
using System.Collections.Generic;
using System.Reflection;
using Terraria.GameContent;
using Terraria.ID;
using Terraria.UI;

namespace Terraria.PortDiag;

// Plan 70 8d4c: the inventory sort battery (command kind 9, entry 903, decision 58; the host route CALL 866 op 11, decision 61).
// Off unless `INV_SORT_BATTERY=1` (registered in SlotClickBattery.Run beside the chest button battery). Written in 8d4c and NOT run:
// the battery and the full gate wait for the user's separate go (decision 58).
// N = 200 deterministic fixture inventories (ten kinds by i % 10, twenty variants by i / 10), each run twice on the census player,
// the local player with no container open:
//   arm A: vanilla's click body (Main.cs 42772-42782): the pending gate, then `ItemSorting.SortInventory()`, then sound 12. The
//          battery logs 12 where vanilla calls `SoundEngine.PlaySound(12)` (the headless server has no sound hook);
//   arm B: `PlayerBridge.RunInvSort` on the same state (the inventory is rebuilt from the state before arm A).
// Compared after each arm: the owner's inventory (presence and each ItemRecord byte), `inventoryChestStack`, `disableVoidBag`, the
// glow arrays (ItemSlot's inventoryGlowTime and inventoryGlowHue, slots 0..57), the sounds (arm B: the player pump's sound commands
// through `ItemSortBridge.SoundLog`), and the world items spawned by the sort (coin overflow: `QuickSpawnItem`, by slot, type, stack).
// Routes: native (the entry ran with no host CALL), declined (the entry ran and the host CALL 11 ran), managed-only (the entry declined
// before any write, so the managed body ran), failed (the native entry failed), and the pending gate (no click in either arm).
// The pending gate is a vanilla click gate (`!LocalPlayerHasPendingInventoryActions()`, driven by `FakeCursorItem`); the entry's
// own pending flag is never set by the wrapper (see PlayerSlotCalls.RunInvSort).
// Prints `[INV-SORT-BATTERY] MISMATCH ...` lines, `[INV-SORT-BATTERY] pending gate ...` and the total line
// `[INV-SORT-BATTERY] states N, native A, declined B, managed-only C, failed F, mismatches M, effect mismatches E, effects compared K`.
// Switches: `INV_SORT_BATTERY=1` runs it; `INV_SORT_NEG=1` (PlayerSlotCalls.RunInvSort) must make it report mismatches.
internal static unsafe class InventorySortBattery
{
	private const int States = 200, InvLen = 59, GlowLen = 58;
	private const int SoundSort = 12;

	private static readonly int[] Palette = { ItemID.Wood, ItemID.DirtBlock, ItemID.IronBar, ItemID.WoodenArrow, ItemID.MusketBall, ItemID.CopperHelmet, ItemID.CopperCoin, ItemID.SilverCoin, ItemID.GoldCoin, ItemID.PlatinumCoin };
	private static readonly int[] CoinTypes = { ItemID.CopperCoin, ItemID.SilverCoin, ItemID.GoldCoin, ItemID.PlatinumCoin };
	private static readonly int[] AmmoTypes = { ItemID.WoodenArrow, ItemID.MusketBall, ItemID.Wood };

	private static readonly FieldInfo GlowTime = typeof(ItemSlot).GetField("inventoryGlowTime", BindingFlags.NonPublic | BindingFlags.Static);
	private static readonly FieldInfo GlowHue = typeof(ItemSlot).GetField("inventoryGlowHue", BindingFlags.NonPublic | BindingFlags.Static);

	/// One fixture: the 59 inventory rows, the `inventoryChestStack` bits, the void-bag lock, and the pending action of the click.
	private sealed class IState
	{
		internal string Name;
		internal readonly Item[] Items = new Item[InvLen];
		internal readonly bool[] Stack = new bool[InvLen];
		internal int VoidBag = -1;
		internal bool Pending;
	}

	private static uint _rng;

	private static int Rnd(int n)
	{
		_rng = _rng * 1664525u + 1013904223u;
		return (int)((_rng >> 8) % (uint)n);
	}

	private static Item Make(int type, int stack, bool fav)
	{
		Item i = new Item();
		i.SetDefaults(type);
		i.stack = Math.Min(stack, Math.Max(1, i.maxStack));
		i.favorited = fav;
		return i;
	}

	/// Fills the rows with random items: `density` percent occupied, the types from `pal`, `favPct` percent favourites.
	private static void Random(Item[] inv, int density, int[] pal, int favPct)
	{
		for (int k = 0; k < InvLen; k++)
			inv[k] = Rnd(100) < density ? Make(pal[Rnd(pal.Length)], 1 + Rnd(99), Rnd(100) < favPct) : new Item();
	}

	/// Fixture i (0..199): the kind is i % 10, the variant is i / 10 (it sets the density and the seed).
	private static IState Gen(int i)
	{
		int kind = i % 10, variant = i / 10;
		_rng = 0x5EED0000u + (uint)(i * 7919);
		var s = new IState();
		Item[] inv = s.Items;
		int density = 20 + variant * 3;
		s.Name = "random mix";
		switch (kind)
		{
			case 0:
				Random(inv, density, Palette, 10);
				break;
			case 1:
				// Overflow: helmets fill the main rows (no room for a coin), the coins of the coin slots must spawn.
				s.Name = "overflow (helmets fill the main rows, coins in the coin slots)";
				for (int k = 0; k < 50; k++) inv[k] = Make(ItemID.CopperHelmet, 1, false);
				inv[50] = Make(ItemID.CopperCoin, 99, false);
				inv[51] = Make(ItemID.SilverCoin, 99, false);
				inv[52] = Make(ItemID.GoldCoin, 1 + variant, false);
				inv[53] = Make(ItemID.PlatinumCoin, 1 + variant % 3, false);
				for (int k = 54; k < InvLen; k++) inv[k] = new Item();
				break;
			case 2:
				s.Name = "empty";
				for (int k = 0; k < InvLen; k++) inv[k] = new Item();
				break;
			case 3:
				s.Name = "ammo";
				Random(inv, 40 + variant, AmmoTypes, 5);
				break;
			case 4:
				s.Name = "favourites";
				Random(inv, density, Palette, 50);
				break;
			case 5:
				s.Name = "item 905 present (no coin sort)";
				Random(inv, density, Palette, 10);
				inv[Rnd(58)] = Make(905, 1, false);
				break;
			case 6:
				s.Name = "locked by inventoryChestStack bits";
				Random(inv, density, Palette, 10);
				for (int b = 0; b < 4; b++) s.Stack[Rnd(InvLen)] = true;
				break;
			case 7:
				s.Name = "coins";
				for (int k = 0; k < InvLen; k++)
					inv[k] = Rnd(100) < density + 20 ? Make(CoinTypes[Rnd(CoinTypes.Length)], 1 + Rnd(99), Rnd(100) < 10) : new Item();
				break;
			case 8:
				s.Name = "pending action (no click)";
				Random(inv, density, Palette, 10);
				s.Pending = true;
				break;
			case 9:
				s.Name = "void bag lock (disableVoidBag)";
				Random(inv, density, Palette, 10);
				s.VoidBag = 0;
				break;
		}
		s.Name = "fixture " + i + " kind " + kind + " variant " + variant + ": " + s.Name;
		return s;
	}

	/// The owner's inventory, the chest-stack bits, the void-bag lock, the cursor item (the pending action) and the world items.
	private static void Setup(Player p, IState s)
	{
		Main.myPlayer = p.whoAmI;
		p.chest = -1;
		for (int k = 0; k < InvLen; k++) p.inventory[k] = s.Items[k].Clone();
		for (int k = 0; k < InvLen; k++) p.inventoryChestStack[k] = s.Stack[k];
		p.disableVoidBag = s.VoidBag;
		FakeCursorItem.Reset();
		if (s.Pending) FakeCursorItem.Add(ItemID.Wood, 1);
		Main.mouseItem = new Item();
	}

	/// No world item is active before an arm: the spawns of the arm are the active ones after it.
	private static void ClearWorld()
	{
		for (int k = 0; k < Main.item.Length; k++) Main.item[k] = new WorldItem();
	}

	/// (slot, type, stack) of every active world item.
	private static List<int> Spawns()
	{
		var l = new List<int>();
		for (int k = 0; k < Main.item.Length; k++)
		{
			WorldItem w = Main.item[k];
			if (w != null && w.active) { l.Add(k); l.Add(w.type); l.Add(w.stack); }
		}
		return l;
	}

	private static void ClearGlow()
	{
		if (GlowTime.GetValue(null) is int[] t) Array.Clear(t, 0, t.Length);
		if (GlowHue.GetValue(null) is float[] h) Array.Clear(h, 0, h.Length);
	}

	/// The 58 glow slots: the times, then the hues' bit patterns. A null array reads as zeros.
	private static int[] GlowSnapshot()
	{
		var v = new int[GlowLen * 2];
		if (GlowTime.GetValue(null) is int[] t) for (int k = 0; k < GlowLen && k < t.Length; k++) v[k] = t[k];
		if (GlowHue.GetValue(null) is float[] h) for (int k = 0; k < GlowLen && k < h.Length; k++) v[GlowLen + k] = BitConverter.ToInt32(BitConverter.GetBytes(h[k]), 0);
		return v;
	}

	private static byte[] RowsBytes(Item[] arr, int n)
	{
		int size = sizeof(NativeItemRecord), stride = size + 1;
		byte[] v = new byte[n * stride];
		fixed (byte* basePtr = v)
		{
			for (int i = 0; i < n; i++)
			{
				if (arr[i] == null) continue;
				v[i * stride] = 1;
				ItemRecordBridge.Pack(arr[i], ref *(NativeItemRecord*)(basePtr + i * stride + 1));
			}
		}
		return v;
	}

	/// The inventory rows (presence and record bytes), then the 59 chest-stack bits, then the void-bag lock (4 bytes).
	private static byte[] Snapshot(Player p)
	{
		byte[] rows = RowsBytes(p.inventory, InvLen);
		byte[] all = new byte[rows.Length + InvLen + 4];
		Buffer.BlockCopy(rows, 0, all, 0, rows.Length);
		for (int k = 0; k < InvLen; k++) all[rows.Length + k] = p.inventoryChestStack[k] ? (byte)1 : (byte)0;
		Buffer.BlockCopy(BitConverter.GetBytes(p.disableVoidBag), 0, all, rows.Length + InvLen, 4);
		return all;
	}

	private static string FirstDiff(byte[] a, byte[] b)
	{
		if (a.Length != b.Length) return "length " + a.Length + " vs " + b.Length;
		for (int k = 0; k < a.Length; k++)
			if (a[k] != b[k]) return "byte " + k + " managed " + a[k] + " native " + b[k];
		return null;
	}

	private static string FirstGlowDiff(int[] a, int[] b)
	{
		for (int k = 0; k < a.Length; k++)
			if (a[k] != b[k]) return (k < GlowLen ? "glow time slot " + k : "glow hue slot " + (k - GlowLen)) + " managed " + a[k] + " native " + b[k];
		return null;
	}

	private static bool SameList(List<int> a, List<int> b)
	{
		if (a.Count != b.Count) return false;
		for (int k = 0; k < a.Count; k++) if (a[k] != b[k]) return false;
		return true;
	}

	internal static void Run(Player p)
	{
		if (p == null) return;
		if (!PortDiagEnv.PlayerLive) { Console.WriteLine("[INV-SORT-BATTERY] not run: PLAYER_LIVE is off"); return; }
		if (!FakeCursorItem.Item.IsAir) { Console.WriteLine("[INV-SORT-BATTERY] not run: the cursor item is not air"); return; }

		int savedMy = Main.myPlayer, savedChest = p.chest, savedVoid = p.disableVoidBag;
		Item[] savedInv = (Item[])p.inventory.Clone();
		bool[] savedBits = (bool[])p.inventoryChestStack.Clone();
		WorldItem[] savedWorld = (WorldItem[])Main.item.Clone();
		Item savedMouse = Main.mouseItem;
		int[] savedGlowTime = GlowTime.GetValue(null) is int[] gt ? (int[])gt.Clone() : null;
		float[] savedGlowHue = GlowHue.GetValue(null) is float[] gh ? (float[])gh.Clone() : null;

		int states = 0, native = 0, declined = 0, managedOnly = 0, pendingGate = 0, failed = 0, mismatches = 0, effMismatches = 0, effCompared = 0;
		int entry = PlayerEntry.InvSort;
		try
		{
			for (int i = 0; i < States; i++)
			{
				IState s = Gen(i);
				states++;

				// Arm A: vanilla's click body (the pending gate, then the sort, then sound 12).
				Setup(p, s);
				ClearGlow();
				ClearWorld();
				bool clickA = !Main.LocalPlayerHasPendingInventoryActions();
				var soundsA = new List<int>();
				if (clickA) { ItemSorting.SortInventory(); soundsA.Add(SoundSort); }
				byte[] rowsA = Snapshot(p);
				int[] glowA = GlowSnapshot();
				List<int> spawnsA = Spawns();

				// Arm B: the wrapper on the same state.
				Setup(p, s);
				ClearGlow();
				ClearWorld();
				ItemSortBridge.SoundLog = new List<int>();
				long n0 = PlayerBridge.NativeCalls(entry), f0 = PlayerBridge.Failures(entry), h0 = ItemSortBridge.InvHostRuns;
				int managedRuns = 0;
				bool handled = PlayerBridge.RunInvSort(p, () =>
				{
					managedRuns++;
					ItemSorting.SortInventory();
					ItemSortBridge.SoundLog.Add(SoundSort);
				});
				List<int> soundsB = ItemSortBridge.SoundLog;
				ItemSortBridge.SoundLog = null;
				long dn = PlayerBridge.NativeCalls(entry) - n0, df = PlayerBridge.Failures(entry) - f0, hostRuns = ItemSortBridge.InvHostRuns - h0;
				byte[] rowsB = Snapshot(p);
				int[] glowB = GlowSnapshot();
				List<int> spawnsB = Spawns();

				if (s.Pending) pendingGate++;
				string where = null;
				if (df != 0) { failed++; where = "native failed"; }
				else if (s.Pending) { if (handled || managedRuns != 0 || dn != 0) where = "pending action: expected no click, handled " + handled + " native " + dn + " managed " + managedRuns; else if (soundsA.Count != 0 || soundsB.Count != 0) where = "pending action: expected no sound (Main.cs 42772 gates the click, decision 62), sounds managed " + soundsA.Count + " native " + soundsB.Count; }
				else if (managedRuns == 1 && dn == 0 && hostRuns == 0 && !handled) managedOnly++;
				else if (handled && dn == 1 && managedRuns == 0 && hostRuns == 0) native++;
				else if (handled && dn == 1 && managedRuns == 0 && hostRuns == 1) declined++;
				else where = "route: handled " + handled + " native " + dn + " host " + hostRuns + " managed " + managedRuns;

				// Effects are compared on every state (a route mismatch does not hide them).
				effCompared += GlowLen + soundsA.Count + spawnsA.Count / 3;
				string glowDiff = FirstGlowDiff(glowA, glowB);
				string soundDiff = SameList(soundsA, soundsB) ? null : "sounds managed [" + string.Join(",", soundsA) + "] native [" + string.Join(",", soundsB) + "]";
				string spawnDiff = SameList(spawnsA, spawnsB) ? null : "spawns managed [" + string.Join(",", spawnsA) + "] native [" + string.Join(",", spawnsB) + "]";
				if (glowDiff != null) effMismatches++;
				if (soundDiff != null) effMismatches++;
				if (spawnDiff != null) effMismatches++;
				if (where == null) { string rd = FirstDiff(rowsA, rowsB); if (rd != null) where = "inventory " + rd; }
				if (where == null && glowDiff != null) where = "glow " + glowDiff;
				if (where == null && soundDiff != null) where = "sound " + soundDiff;
				if (where == null && spawnDiff != null) where = "spawn " + spawnDiff;
				if (where != null)
				{
					mismatches++;
					Console.WriteLine("[INV-SORT-BATTERY] MISMATCH " + s.Name + ": " + where);
				}
			}
		}
		finally
		{
			for (int k = 0; k < savedWorld.Length; k++) Main.item[k] = savedWorld[k];
			Array.Copy(savedInv, p.inventory, savedInv.Length);
			Array.Copy(savedBits, p.inventoryChestStack, savedBits.Length);
			p.disableVoidBag = savedVoid;
			p.chest = savedChest;
			FakeCursorItem.Reset();
			Main.mouseItem = savedMouse;
			ItemSortBridge.SoundLog = null;
			if (savedGlowTime != null && GlowTime.GetValue(null) is int[] rt) Array.Copy(savedGlowTime, rt, Math.Min(rt.Length, savedGlowTime.Length));
			if (savedGlowHue != null && GlowHue.GetValue(null) is float[] rh) Array.Copy(savedGlowHue, rh, Math.Min(rh.Length, savedGlowHue.Length));
			Main.myPlayer = savedMy;
		}
		Console.WriteLine("[INV-SORT-BATTERY] pending gate (no click in either arm) " + pendingGate + " states");
		Console.WriteLine("[INV-SORT-BATTERY] states " + states + ", native " + native + ", declined " + declined + ", managed-only " + managedOnly + ", failed " + failed + ", mismatches " + mismatches + ", effect mismatches " + effMismatches + ", effects compared " + effCompared);
	}
}
