using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

// Plan 70 8d2e part A (decision 44, design D1): the managed side of the native chest store (rust/crates/terraria_rs/src/
// chest_store.rs, the `trs_chest_*` exports). The rewriter mode `chest-handle` makes `Chest.item` a property over the stable
// array `itemArr`, and `Chest.name` a property that marks the chest; the hooks below keep the store in step with the registry
// (`Chest.Assign`, `RemoveChest`, `Clear`, `Resize`, the item setter).
//
// Rules:
// - Only a REGISTERED world chest is mirrored: `Main.chest[c.index] == c` and not a bank (a temporary chest that shares an
//   index is ignored, so it cannot overwrite a world entry).
// - Managed to store: a chest whose item array or name was read through the handle is "borrowed"; `FlushAll` packs its rows
//   and name into the store (rows that differ are replaced). `EndTick` flushes at every tick end, the census before it reads.
// - Store to managed: a native write (dirty row) is applied to the same `Item` objects when the managed getter next runs
//   (`Touch`), so a managed reader never sees a stale row. Applying does not mark the chest borrowed again (the flush would
//   compare equal anyway).
// - Off: `CHEST_STORE=0`, or the layout check fails. Then the handle does nothing and the managed code runs alone.
//
// Single thread: the borrowed set is used only by the managed phases (plan 70 8d2e (b), check 6).
internal static unsafe class ChestBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_layout(int* words, int cap);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_record_layout(out int recordSize, out int recordFields);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_reset();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_assign(int index, int x, int y, int flags, int count, NativeItemRecord* items, byte* present, char* name, int nameLen);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_put(int index, NativeItemRecord* items, byte* present, int count, char* name, int nameLen);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_resized(int index, NativeItemRecord* items, byte* present, int count);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_remove(int index);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_chest_count();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_chest_find(int x, int y);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_chest_info(int index, ChestInfoC* info);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_chest_get_item(int index, int slot, NativeItemRecord* record, byte* present);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_chest_get_name(int index, char* name, int cap);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_dirty_count(int index);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_take_dirty(int index, int* slots, int cap);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_chest_native_set_item(int index, int slot, NativeItemRecord* record, byte present);

	internal const int WorldChests = 8000;
	internal const int MaxItems = 200;
	internal const int NameLen = 20;

	/// `trs_chest_info` fields (the Rust `ChestInfoC`, 32 bytes).
	[StructLayout(LayoutKind.Sequential)]
	internal struct ChestInfoC
	{
		public int X, Y, MaxItems, Flags, NameLen, Present;
		public uint Epoch;
		public int Dirty;
	}

	private static int _state; // 0 not checked, 1 on, 2 off
	private static readonly HashSet<Chest> _borrowed = new HashSet<Chest>();
	private static readonly NativeItemRecord[] _rows = new NativeItemRecord[MaxItems];
	private static readonly byte[] _present = new byte[MaxItems];
	private static readonly char[] _name = new char[NameLen];
	private static readonly int[] _slots = new int[MaxItems];

	/// Counters for the census lines (plan 70 8d2e part A status).
	internal static long FlushedRows, FlushErrors, NativeApplied, NativeErrors, NativeWrites, Syncs;

	// Negative tests of the census (census runs only; expect mismatches): CHEST_TEST_NOFLUSH=1 skips the managed-to-store
	// flush, CHEST_TEST_NOAPPLY=1 skips the store-to-managed apply.
	internal static readonly bool TestNoFlush = PortDiagEnv.Get("CHEST_TEST_NOFLUSH") == "1";
	internal static readonly bool TestNoApply = PortDiagEnv.Get("CHEST_TEST_NOAPPLY") == "1";

	internal static bool On
	{
		get
		{
			if (_state == 0) Init();
			return _state == 1;
		}
	}

	private static void Init()
	{
		_state = 2;
		if (PortDiagEnv.Get("CHEST_STORE") == "0") return;
		int* words = stackalloc int[8];
		int n = trs_chest_layout(words, 8);
		if (n != 5 || words[0] != sizeof(NativeItemRecord) || words[1] != WorldChests || words[2] != MaxItems || words[3] != NameLen || words[4] != 256)
		{
			Console.WriteLine("[CHEST] store off: layout check failed (words " + n + ")");
			return;
		}
		// The record's size and field count only. ItemRecordBridge.SelfCheck is NOT called here: it runs the random-state
		// checks and caches its result, and at startup it would fail (Main.rand is not set yet) and switch the item pump off.
		int recSize, recFields;
		if (trs_item_record_layout(out recSize, out recFields) != 0 || recSize != sizeof(NativeItemRecord) || recFields != 106)
		{
			Console.WriteLine("[CHEST] store off: item record layout " + recSize + "/" + recFields + " (managed " + sizeof(NativeItemRecord) + "/106)");
			return;
		}
		trs_chest_reset();
		_state = 1;
	}

	/// The world chest is registered: `Main.chest[index]` is this object and it is not a bank.
	internal static bool Registered(Chest c)
	{
		return c != null && !c.bankChest && c.index >= 0 && c.index < WorldChests && Main.chest != null && Main.chest[c.index] == c;
	}

	/// The handle getter (`Chest.item`): applies native rows that are waiting for this chest and borrows the chest.
	internal static void Touch(Chest c)
	{
		if (!On || !Registered(c)) return;
		if (!TestNoApply && trs_chest_dirty_count(c.index) > 0) ApplyNative(c);
		_borrowed.Add(c);
	}

	/// The handle's name setter: the chest is borrowed (the name is flushed with the rows).
	internal static void NameChanged(Chest c)
	{
		if (!On || !Registered(c)) return;
		_borrowed.Add(c);
	}

	/// The item array was replaced or resized (`Chest.Resize`, the item setter): the store takes the whole chest.
	internal static void Replaced(Chest c)
	{
		if (!On || !Registered(c)) return;
		FullSync(c);
	}

	/// `Chest.Assign` (the registry now holds `chest`): the store entry is created or replaced with the full state.
	internal static void Assigned(Chest chest)
	{
		if (!On || !Registered(chest)) return;
		FullSync(chest);
	}

	/// `Chest.RemoveChest`: the entry and its coordinate key go (the store removes its own x and y).
	internal static void Removed(int index)
	{
		if (!On || index < 0 || index >= WorldChests) return;
		if (trs_chest_remove(index) != 0) FlushErrors++;
	}

	/// `Chest.Clear`: every entry goes; no chest is borrowed any more.
	internal static void Cleared()
	{
		if (!On) return;
		_borrowed.Clear();
		trs_chest_reset();
	}

	/// Flushes every borrowed chest into the store (managed to native). Called at each tick end and by the census.
	internal static void FlushAll()
	{
		if (!On || _borrowed.Count == 0 || TestNoFlush) return;
		var list = new List<Chest>(_borrowed);
		_borrowed.Clear();
		foreach (Chest c in list)
		{
			if (Registered(c)) Flush(c);
		}
	}

	internal static void EndTick() => FlushAll();

	/// A native write to one row (the rule of plan 70 8d2e (b): the managed changes are flushed first, then the native write
	/// is made; the managed getter applies it later). Census fixture and tests only in part A.
	internal static int NativeSet(int index, int slot, NativeItemRecord rec, byte present)
	{
		if (!On) return -1;
		FlushAll();
		NativeWrites++;
		return trs_chest_native_set_item(index, slot, &rec, present);
	}

	private static void Flush(Chest c)
	{
		// Pending native rows reach the managed objects before the rows are packed (a native write is never overwritten by a
		// stale managed row; Rust's put also refuses dirty rows).
		if (!TestNoApply && trs_chest_dirty_count(c.index) > 0) ApplyNative(c);
		int n;
		fixed (NativeItemRecord* rows = _rows)
		fixed (byte* present = _present)
		fixed (char* name = _name)
		{
			n = Pack(c, rows, present, name, out int nameLen);
			int changed = trs_chest_put(c.index, rows, present, n, name, nameLen);
			if (changed < 0) FlushErrors++;
			else FlushedRows += changed;
		}
	}

	private static void FullSync(Chest c)
	{
		Syncs++;
		fixed (NativeItemRecord* rows = _rows)
		fixed (byte* present = _present)
		fixed (char* name = _name)
		{
			int n = Pack(c, rows, present, name, out int nameLen);
			// The item count can exceed the store's limit only if a mod adds more than 200 rows: the store refuses, and
			// the census reports the missing entry.
			int status = trs_chest_assign(c.index, c.x, c.y, c.bankChest ? 1 : 0, n, rows, present, name, nameLen);
			if (status != 0) FlushErrors++;
		}
	}

	/// Packs the managed rows (a null row is presence 0 and a zero record) and the name (at most `NameLen` units).
	private static int Pack(Chest c, NativeItemRecord* rows, byte* present, char* name, out int nameLen)
	{
		Item[] arr = c.itemArr;
		int n = arr.Length;
		for (int j = 0; j < n; j++)
		{
			NativeItemRecord* r = rows + j;
			Item it = arr[j];
			if (it == null)
			{
				present[j] = 0;
				*r = default;
			}
			else
			{
				present[j] = 1;
				ItemRecordBridge.Pack(it, ref *r);
			}
		}
		string nm = c.name ?? string.Empty;
		nameLen = Math.Min(nm.Length, NameLen);
		for (int k = 0; k < nameLen; k++) name[k] = nm[k];
		return n;
	}

	private static void ApplyNative(Chest c)
	{
		int n;
		fixed (int* slots = _slots)
		{
			n = trs_chest_take_dirty(c.index, slots, MaxItems);
			if (n < 0)
			{
				NativeErrors++;
				return;
			}
			Item[] arr = c.itemArr;
			NativeItemRecord rec;
			byte pres;
			for (int k = 0; k < n; k++)
			{
				int s = slots[k];
				if (s < 0 || s >= arr.Length || trs_chest_get_item(c.index, s, &rec, &pres) != 0)
				{
					NativeErrors++;
					continue;
				}
				if (pres == 0)
				{
					arr[s] = null;
				}
				else
				{
					if (arr[s] == null) arr[s] = new Item();
					ItemRecordBridge.Apply(arr[s], ref rec);
				}
			}
		}
		NativeApplied += n;
	}
}

// The census (`CHEST_CENSUS=1`, plan 70 8d2e part A): at each tick end, after the flush, every world chest of `Main.chest`
// is compared with the store: presence, index, x, y, maxItems, name, the coordinate key, and each row (presence and every
// ItemRecord field, byte for byte through `ItemRecordBridge.FirstDifference`). A registry entry without a store entry, or
// the reverse, is a mismatch. Reading `c.item` goes through the handle, so pending native rows are applied before the check.
//
// `CHEST_CENSUS_FIXTURE=1` changes chests in the census run, so the census is not vacuous when the scripted world has
// no chest activity: every 100th tick a managed swap of two rows and a rename (through the handle), and a native write of
// one row (`trs_chest_native_set_item`, applied to the managed object by the getter). The fixture is off in the gate
// runs; it is named as a census-only mutation in plan 70.
internal static unsafe class ChestCensus
{
	internal static readonly bool On = PortDiagEnv.Get("CHEST_CENSUS") == "1";
	internal static readonly bool Fixture = PortDiagEnv.Get("CHEST_CENSUS_FIXTURE") == "1";

	private static long _ticks, _mismatches, _rowsCompared, _nonEmptyCompared, _chestsCompared, _maxChests;
	private static long _fixtureSwaps, _fixtureNative, _fixtureNames, _fixtureFieldWrites;
	private static string _firstMismatch;

	internal static void EndTick(long tick)
	{
		if (!On) return;
		_ticks++;
		if (Fixture && ChestBridge.On && tick % 100 == 50) RunFixture(tick);
		ChestBridge.FlushAll();
		Compare(tick);
	}

	private static void Mismatch(int index, string what)
	{
		_mismatches++;
		if (_firstMismatch == null) _firstMismatch = "chest " + index + ": " + what;
		if (_mismatches <= 20) Console.WriteLine("[CHEST] mismatch chest " + index + ": " + what);
	}

	private static void Compare(long tick)
	{
		long chests = 0, rows = 0, nonEmpty = 0;
		if (!ChestBridge.On)
		{
			return;
		}
		for (int i = 0; i < ChestBridge.WorldChests; i++)
		{
			Chest c = Main.chest[i];
			ChestBridge.ChestInfoC info;
			int st = ChestBridge.trs_chest_info(i, &info);
			if (c == null)
			{
				if (st == 0) Mismatch(i, "store entry without a managed chest");
				continue;
			}
			if (st != 0)
			{
				Mismatch(i, "managed chest without a store entry (status " + st + ")");
				continue;
			}
			chests++;
			Item[] arr = c.item; // the handle: applies pending native rows, borrows the chest
			if (c.index != i) Mismatch(i, "index " + c.index);
			if (info.X != c.x || info.Y != c.y) Mismatch(i, "x,y " + info.X + "," + info.Y + " vs " + c.x + "," + c.y);
			if (info.MaxItems != arr.Length) Mismatch(i, "maxItems " + info.MaxItems + " vs " + arr.Length);
			if (ChestBridge.trs_chest_find(c.x, c.y) != i) Mismatch(i, "coordinate key does not map to this chest");
			string nm = c.name ?? string.Empty;
			if (nm.Length > ChestBridge.NameLen) Mismatch(i, "name longer than " + ChestBridge.NameLen + " units");
			else
			{
				char* nb = stackalloc char[ChestBridge.NameLen];
				int nl = ChestBridge.trs_chest_get_name(i, nb, ChestBridge.NameLen);
				bool same = nl == nm.Length;
				for (int k = 0; same && k < nl; k++) same = nb[k] == nm[k];
				if (!same) Mismatch(i, "name \"" + nm + "\" (store length " + nl + ")");
			}
			for (int j = 0; j < arr.Length; j++)
			{
				NativeItemRecord sr = default, mr = default;
				byte sp;
				if (ChestBridge.trs_chest_get_item(i, j, &sr, &sp) != 0) { Mismatch(i, "row " + j + " unreadable"); continue; }
				Item it = arr[j];
				byte mp = (byte)(it == null ? 0 : 1);
				rows++;
				if (sp != mp) { Mismatch(i, "row " + j + " presence " + sp + " vs " + mp); continue; }
				if (it == null) continue;
				ItemRecordBridge.Pack(it, ref mr);
				if (it.stack > 0) nonEmpty++;
				string d = ItemRecordBridge.FirstDifference(&sr, &mr);
				if (d != null) Mismatch(i, "row " + j + " " + d);
			}
		}
		long storeCount = ChestBridge.trs_chest_count();
		long managed = 0;
		for (int i = 0; i < ChestBridge.WorldChests; i++) if (Main.chest[i] != null) managed++;
		if (storeCount != managed) Mismatch(-1, "entry count store " + storeCount + " vs managed " + managed);
		_chestsCompared += chests;
		_rowsCompared += rows;
		_nonEmptyCompared += nonEmpty;
		if (chests > _maxChests) _maxChests = chests;
		if (tick % 600 == 0 || tick == 1)
			Console.WriteLine("[CHEST] census tick " + tick + ": chests " + chests + " (store " + storeCount + "), rows " + rows + ", non-empty " + nonEmpty + ", mismatches " + _mismatches);
	}

	// The fixture (census runs only): up to 20 world chests per fixture tick. Managed moves go through the handle (a swap of two
	// rows that differ, an in-place field write on a row that only the tick-end flush can see, a rename); the native write is
	// applied to the managed row by the next getter. Counted only when something changed.
	private static void RunFixture(long tick)
	{
		int touched = 0;
		for (int i = 0; i < ChestBridge.WorldChests && touched < 20; i++)
		{
			Chest c = Main.chest[i];
			if (c == null || c.bankChest) continue;
			Item[] arr = c.item;
			if (arr.Length < 3 || arr[0] == null || arr[1] == null) continue;
			touched++;
			if (arr[0].type != arr[1].type || arr[0].stack != arr[1].stack)
			{
				Item t = arr[0];
				arr[0] = arr[1];
				arr[1] = t;
				_fixtureSwaps++;
			}
			if (arr[2] != null && arr[2].stack > 1)
			{
				arr[2].stack--;
				_fixtureFieldWrites++;
			}
			c.name = "Fx" + (tick % 1000);
			_fixtureNames++;
			NativeItemRecord rec;
			byte pres;
			if (ChestBridge.trs_chest_get_item(i, 2, &rec, &pres) == 0)
			{
				rec.stack = rec.stack + 1;
				if (ChestBridge.NativeSet(i, 2, rec, 1) == 0) _fixtureNative++;
			}
		}
	}

	internal static void Report()
	{
		if (!On) return;
		Console.WriteLine("[CHEST] census: ticks " + _ticks + ", chests compared " + _chestsCompared + " (max per tick " + _maxChests + "), rows compared " + _rowsCompared + ", non-empty items compared " + _nonEmptyCompared + ", mismatches " + _mismatches + (_firstMismatch == null ? "" : " first=\"" + _firstMismatch + "\""));
		Console.WriteLine("[CHEST] flush: rows changed " + ChestBridge.FlushedRows + ", syncs " + ChestBridge.Syncs + ", native writes " + ChestBridge.NativeWrites + ", native rows applied " + ChestBridge.NativeApplied + ", errors flush " + ChestBridge.FlushErrors + " native " + ChestBridge.NativeErrors);
		if (Fixture) Console.WriteLine("[CHEST] fixture: managed swaps " + _fixtureSwaps + ", in-place field writes " + _fixtureFieldWrites + ", renames " + _fixtureNames + ", native writes " + _fixtureNative);
	}
}
