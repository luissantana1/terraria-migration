using System;
using System.Runtime.InteropServices;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Plans/59 ABI 36 step 2: the pure item arithmetic against managed, through the direct exports of item/exports.rs.
// Sweeps: prices (buyPrice, sellPrice over a grid), store value, CanStack over types and prefixes, TryAddStack over slot
// and amount grids, and TryGetPrefixStatMultipliersForItem over every prefix times a grid of item fields. Runs from
// ItemRecordBridge.SelfCheck when ITEM_VALUE_SWEEP=1, once, and prints one summary line per group.
internal static unsafe class ItemValueSweep
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_price(int platinum, int gold, int silver, int copper, int sell);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_store_value(int hasCustom, int custom, int value);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_can_stack(int type1, int prefix1, int type2, int prefix2);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_try_add_stack(int slotType, int slotStack, int slotMax, int itemType, int amountLeft, int airMax, StackOut* o);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_prefix_multipliers(int prefix, int damage, int useAnimation, int mana, float knockBack, PrefixOut* o);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_prefix_rarity(int rare, float num2);

	[StructLayout(LayoutKind.Sequential)]
	private struct StackOut { public int ItemType, Stack, MaxStack, Left; }

	[StructLayout(LayoutKind.Sequential)]
	private struct PrefixOut { public float Dmg, Kb, Spd, Size, Shtspd, Mcst; public int Crt, Tagdmg, Arpen; public float Value; }

	private static bool _ran;

	internal static void RunIfRequested()
	{
		if (_ran || Environment.GetEnvironmentVariable("ITEM_VALUE_SWEEP") != "1") return;
		_ran = true;
		Run();
	}

	private static bool Same(float a, float b) => BitConverter.SingleToInt32Bits(a) == BitConverter.SingleToInt32Bits(b);

	internal static void Run()
	{
		if (!Rust.Available())
		{
			Console.WriteLine("[ITEM] value sweep: bridge down, not run");
			return;
		}
		UnifiedRandom rand = Main.rand;
		int[] saved = new int[56];
		bool haveRng = UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved);
		UnifiedRandomBridge.BeginSuppressed();
		int[] n = new int[4], bad = new int[4];
		string[] first = new string[4];
		string[] names = { "price", "store", "canStack", "tryAddStack" };
		string prefixLine;
		try
		{
			// Prices: every grid point, buy and sell.
			int[] ps = { -2, -1, 0, 1, 2, 7, 13 }, gs = { 0, 1, 2, 50, 99, 100 }, ss = { 0, 1, 50, 99, 100 }, cs = { -7, 0, 1, 25, 99, 100, 250 };
			foreach (int p in ps) foreach (int g in gs) foreach (int s in ss) foreach (int c in cs) foreach (int sell in new[] { 0, 1 })
			{
				int managed = sell == 1 ? Item.sellPrice(p, g, s, c) : Item.buyPrice(p, g, s, c);
				int native = trs_item_price(p, g, s, c, sell);
				Count(0, managed == native, "p=" + p + " g=" + g + " s=" + s + " c=" + c + " sell=" + sell + " managed=" + managed + " native=" + native, ref n, ref bad, ref first);
			}
			// Store value: the custom price when set, else the value.
			foreach (int has in new[] { 0, 1 }) foreach (int custom in new[] { -5, 0, 1, 100 }) foreach (int value in new[] { 0, 7, 999 })
			{
				Item it = new Item();
				it.value = value;
				it.shopCustomPrice = has == 1 ? custom : (int?)null;
				int managed = it.GetStoreValue();
				int native = trs_item_store_value(has, custom, value);
				Count(1, managed == native, "has=" + has + " custom=" + custom + " value=" + value, ref n, ref bad, ref first);
			}
			// CanStack: types and prefixes (bytes), both orders.
			// ABI 36 G5: wider grid (coins, torches, ammo, a 9999-stack material, an unstackable tool, the last vanilla id).
			int[] types = { 0, 1, 2, 3, 5, 8, 40, 71, 74, 97, 3930, ItemID.Count - 1 }, prefixes = { 0, 1, 2, 62, 81, 255 };
			foreach (int t1 in types) foreach (int t2 in types) foreach (int p1 in prefixes) foreach (int p2 in prefixes)
			{
				Item a = new Item(); a.type = t1; a.prefix = (byte)p1;
				Item b = new Item(); b.type = t2; b.prefix = (byte)p2;
				bool managed = Item.CanStack(a, b);
				int native = trs_item_can_stack(t1, p1, t2, p2);
				Count(2, native == (managed ? 1 : 0), "t1=" + t1 + " p1=" + p1 + " t2=" + t2 + " p2=" + p2, ref n, ref bad, ref first);
			}
			// TryAddStack: a slot grid against each item type and amount; the air max is SetDefaults' maxStack, as the caller gives it.
			// ABI 36 G5: wider grid: stacks and maxes at the 99/100/9999 edges, coins (100), torches and ammo (9999), an
			// unstackable tool, and amounts up to int.MaxValue (the overflow edge of stack + amount).
			int[] slotTypes = { 0, 1, 5, 8, 40, 71, 74 }, slotStacks = { 0, 1, 50, 99, 100, 9998, 9999 }, slotMaxes = { 0, 1, 99, 100, 9999 },
				itemTypes = { 0, 1, 5, 7, 8, 40, 71, 74 }, amounts = { -3, 0, 1, 30, 200, 9999, int.MaxValue };
			foreach (int st in slotTypes) foreach (int ss0 in slotStacks) foreach (int sm in slotMaxes) foreach (int it0 in itemTypes) foreach (int amt in amounts)
			{
				Item probe = new Item();
				probe.SetDefaults(it0);
				int airMax = probe.maxStack;
				Item slot = new Item(); slot.type = st; slot.stack = ss0; slot.maxStack = sm;
				int left = amt;
				bool added = slot.TryAddStack(it0, ref left);
				StackOut o;
				int native = trs_item_try_add_stack(st, ss0, sm, it0, amt, airMax, &o);
				bool same = native == (added ? 1 : 0) && o.ItemType == slot.type && o.Stack == slot.stack && o.MaxStack == slot.maxStack && o.Left == left;
				Count(3, same, "slot=(" + st + "," + ss0 + "," + sm + ") item=" + it0 + " amt=" + amt + " managed=(" + slot.type + "," + slot.stack + "," + slot.maxStack + "," + left + "," + added + ") native=(" + o.ItemType + "," + o.Stack + "," + o.MaxStack + "," + o.Left + "," + native + ")", ref n, ref bad, ref first);
			}
			// Prefix multipliers: every prefix id against a grid of the item fields it reads.
			int pn = 0, pbad = 0; string pfirst = null;
			int[] dmgs = { 0, 1, 20, 100 }, uas = { 0, 1, 8, 30 }, manas = { 0, 1, 10 };
			float[] kbs = { 0f, 1f, 4f };
			for (int prefix = 0; prefix <= 100; prefix++) foreach (int d in dmgs) foreach (int ua in uas) foreach (int mana in manas) foreach (float kb in kbs)
			{
				Item it = new Item();
				it.damage = d; it.useAnimation = ua; it.mana = mana; it.knockBack = kb;
				bool ok = it.TryGetPrefixStatMultipliersForItem(prefix, out float dmg, out float kbm, out float spd, out float size, out float shtspd, out float mcst, out int crt, out int tagdmg, out int arpen, out float value);
				PrefixOut o;
				int code = trs_item_prefix_multipliers(prefix, d, ua, mana, kb, &o);
				bool same = code == (ok ? 1 : 0) && (!ok || (Same(dmg, o.Dmg) && Same(kbm, o.Kb) && Same(spd, o.Spd) && Same(size, o.Size) && Same(shtspd, o.Shtspd) && Same(mcst, o.Mcst) && crt == o.Crt && tagdmg == o.Tagdmg && arpen == o.Arpen && Same(value, o.Value)));
				pn++;
				if (!same) { pbad++; if (pfirst == null) pfirst = "prefix=" + prefix + " d=" + d + " ua=" + ua + " mana=" + mana + " kb=" + kb + " managed=" + ok + " native=" + code; }
			}
			prefixLine = "[ITEM] prefix multipliers sweep: cases " + pn + ", mismatches " + pbad + (pfirst != null ? ", first mismatch " + pfirst : "");
		}
		catch (Exception e)
		{
			Console.WriteLine("[ITEM] value sweep: exception " + e.GetType().Name + ": " + e.Message);
			return;
		}
		finally
		{
			UnifiedRandomBridge.EndSuppressed();
			if (haveRng) UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
		}
		for (int g = 0; g < 4; g++)
			Console.WriteLine("[ITEM] " + names[g] + " sweep: cases " + n[g] + ", mismatches " + bad[g] + (first[g] != null ? ", first mismatch " + first[g] : ""));
		Console.WriteLine(prefixLine);
	}

	private static void Count(int group, bool same, string where, ref int[] n, ref int[] bad, ref string[] first)
	{
		n[group]++;
		if (same) return;
		bad[group]++;
		if (first[group] == null) first[group] = where;
	}
}
