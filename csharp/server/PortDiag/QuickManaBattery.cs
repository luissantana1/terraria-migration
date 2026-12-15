using System;
using System.Collections.Generic;
using System.Reflection;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 70 8d2e B7: the QuickMana void-bag battery. Each state is built twice on the census player: vanilla's managed
// CheckManaCSharp (its QuickMana runs managed), then the wrapper CheckMana (native entry 226; the void-bag branch is
// native except for a bank4 candidate, which is CALL 552, the managed QuickMana). Compared: the return value, statMana,
// potionDelay, manaPotionDelay, the 59 inventory rows and the 40 bank4 rows (every ItemRecord byte).
// Prints `[QM-BATTERY] states N, native a, declined-552 b (expected e), declined-entry c, failed f, mismatches m`.
// QM_BATTERY_NEG=1 negative: the second arm skips ChestBridge.BeforeNative (the store keeps the previous state's bank
// rows), so the native bank read must disagree somewhere and the battery must fail. SLOT_CHEST_BATTERY=0 skips it
// (it runs from SlotClickBattery.Run under the same switch).
internal static unsafe class QuickManaBattery
{
	private const int CallQuickMana = 552;

	private struct QState
	{
		public string Name;
		public bool Bag, InvPotion, Delay, Flower, Block, Cursed, Dead, Disable;
		public int BankKind; // 0 none, 1 potion stack 3 (row 7), 2 potion stack 0 (row 7), 3 dirt, no heal (row 7), 4 potion stack 2 (row 39)
	}

	private static Item Mk(int type, int stack)
	{
		Item i = new Item();
		i.SetDefaults(type);
		i.stack = stack;
		return i;
	}

	private static List<QState> States()
	{
		var l = new List<QState>();
		foreach (bool bag in new[] { false, true })
			foreach (bool inv in new[] { false, true })
				foreach (int bank in new[] { 0, 1, 2, 3, 4 })
					foreach (bool delay in new[] { false, true })
					{
						var s = new QState { Bag = bag, InvPotion = inv, BankKind = bank, Delay = delay, Flower = true };
						s.Name = "bag " + bag + ", inv potion " + inv + ", bank kind " + bank + ", potion delay " + delay;
						l.Add(s);
					}
		QState b1 = new QState { Bag = true, BankKind = 1, Flower = false, Name = "bag, bank potion, no mana flower" };
		QState b2 = new QState { Bag = true, BankKind = 1, Block = true, Flower = true, Name = "bag, bank potion, blockQuickMana" };
		QState b3 = new QState { Bag = true, BankKind = 1, Cursed = true, Flower = true, Name = "bag, bank potion, cursed" };
		QState b4 = new QState { Bag = true, BankKind = 1, Dead = true, Flower = true, Name = "bag, bank potion, dead" };
		QState b5 = new QState { Bag = true, BankKind = 1, Disable = true, Flower = true, Name = "bag, bank potion, disableVoidBag" };
		QState b6 = new QState { Bag = true, BankKind = 4, Disable = true, Delay = true, Flower = true, Name = "bag, bank potion row 39, disableVoidBag, potion delay" };
		l.Add(b1); l.Add(b2); l.Add(b3); l.Add(b4); l.Add(b5); l.Add(b6);
		return l;
	}

	// Vanilla QuickMana's decision for a state, for the expected count: a bank4 candidate exists only with a void bag,
	// no inventory candidate, a mana flower, no block, no curse or death, and a bank row that qualifies (a potion needs
	// no potion delay).
	private static bool ExpectDeclined(QState s)
	{
		if (!s.Bag || s.InvPotion || !s.Flower || s.Block || s.Cursed || s.Dead) return false;
		bool candidate = s.BankKind == 1 || s.BankKind == 4;
		return candidate && !s.Delay;
	}

	private static void Build(Player p, QState s, bool flush)
	{
		for (int i = 0; i < 59; i++) p.inventory[i] = new Item();
		if (s.Bag) p.inventory[10] = Mk(ItemID.VoidLens, 1);
		if (s.InvPotion) p.inventory[4] = Mk(ItemID.ManaPotion, 3);
		for (int i = 0; i < p.bank4.item.Length; i++) p.bank4.item[i] = new Item();
		switch (s.BankKind)
		{
			case 1: p.bank4.item[7] = Mk(ItemID.ManaPotion, 3); break;
			case 2: p.bank4.item[7] = Mk(ItemID.ManaPotion, 1); p.bank4.item[7].stack = 0; break;
			case 3: p.bank4.item[7] = Mk(ItemID.DirtBlock, 5); break;
			case 4: p.bank4.item[39] = Mk(ItemID.ManaPotion, 2); break;
		}
		p.potionDelay = s.Delay ? 60 : 0;
		p.manaPotionDelay = 0;
		p.statMana = 0;
		p.manaFlower = s.Flower;
		p.cursed = s.Cursed;
		p.dead = s.Dead;
		p.disableVoidBag = s.Disable ? 1 : -1;
		if (flush) ChestBridge.BeforeNative();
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

	private static byte[] Snapshot(Player p, bool result)
	{
		var parts = new List<byte>();
		parts.Add((byte)(result ? 1 : 0));
		parts.AddRange(BitConverter.GetBytes(p.statMana));
		parts.AddRange(BitConverter.GetBytes(p.potionDelay));
		parts.AddRange(BitConverter.GetBytes(p.manaPotionDelay));
		Item[] inv = new Item[59];
		for (int i = 0; i < 59; i++) inv[i] = p.inventory[i];
		parts.AddRange(RowsBytes(inv));
		parts.AddRange(RowsBytes(p.bank4.item));
		return parts.ToArray();
	}

	internal static void Run(Player p)
	{
		if (!ChestBridge.On) { Console.WriteLine("[QM-BATTERY] off: the chest store is off"); return; }
		MethodInfo managed = typeof(Player).GetMethod("CheckManaCSharp", BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
		if (managed == null) { Console.WriteLine("[QM-BATTERY] CheckManaCSharp not found: not run"); return; }
		bool neg = PortDiagEnv.Get("QM_BATTERY_NEG") == "1";
		Item[] savedInv = new Item[59];
		for (int i = 0; i < 59; i++) savedInv[i] = p.inventory[i];
		Item[] savedBank4 = (Item[])p.bank4.item.Clone();
		int savedPotionDelay = p.potionDelay, savedManaPotionDelay = p.manaPotionDelay, savedStatMana = p.statMana;
		bool savedFlower = p.manaFlower, savedCursed = p.cursed, savedDead = p.dead;
		int savedDisable = p.disableVoidBag;
		int states = 0, native = 0, declined552 = 0, declinedEntry = 0, failed = 0, mismatches = 0, expected = 0;
		try
		{
			foreach (QState s in States())
			{
				states++;
				if (ExpectDeclined(s)) expected++;
				Build(p, s, !neg);
				bool a = (bool)managed.Invoke(p, new object[] { 50, false, s.Block });
				byte[] sa = Snapshot(p, a);
				// The second arm: the same state, rebuilt, then the wrapper (flushed unless the negative is on).
				Build(p, s, !neg);
				long n0 = PlayerBridge.NativeCalls(PlayerEntry.CheckMana), d0 = PlayerBridge.DeclinedCalls(PlayerEntry.CheckMana), f0 = PlayerBridge.Failures(PlayerEntry.CheckMana);
				long r0 = PlayerBridge.ReflectedCallCounts[CallQuickMana];
				bool b = p.CheckMana(50, false, s.Block);
				long dn = PlayerBridge.NativeCalls(PlayerEntry.CheckMana) - n0, dd = PlayerBridge.DeclinedCalls(PlayerEntry.CheckMana) - d0, df = PlayerBridge.Failures(PlayerEntry.CheckMana) - f0;
				long dr = PlayerBridge.ReflectedCallCounts[CallQuickMana] - r0;
				byte[] sb = Snapshot(p, b);
				if (df > 0) failed++;
				else if (dn == 0) declinedEntry++;
				else if (dr > 0) { declined552++; Console.WriteLine("[QM-BATTERY] CALL552 " + s.Name); }
				else native++;
				bool same = sa.Length == sb.Length;
				for (int k = 0; same && k < sa.Length; k++) same = sa[k] == sb[k];
				if (!same)
				{
					mismatches++;
					Console.WriteLine("[QM-BATTERY] MISMATCH " + s.Name + ": managed " + a + " native " + b + " (rows " + sa.Length + "/" + sb.Length + ")");
				}
				if (dd > 0) Console.WriteLine("[QM-BATTERY] DECLINED " + s.Name);
			}
		}
		finally
		{
			for (int i = 0; i < 59; i++) p.inventory[i] = savedInv[i];
			for (int i = 0; i < savedBank4.Length; i++) p.bank4.item[i] = savedBank4[i];
			p.potionDelay = savedPotionDelay;
			p.manaPotionDelay = savedManaPotionDelay;
			p.statMana = savedStatMana;
			p.manaFlower = savedFlower;
			p.cursed = savedCursed;
			p.dead = savedDead;
			p.disableVoidBag = savedDisable;
		}
		Console.WriteLine("[QM-BATTERY] states " + states + ", native " + native + ", declined-552 " + declined552 + " (expected " + expected + "), declined-entry " + declinedEntry + ", failed " + failed + ", mismatches " + mismatches + (neg ? " (NEGATIVE: flush skipped)" : ""));
	}
}
