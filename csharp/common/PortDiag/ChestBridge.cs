using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Terraria.ID;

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
// Plan 70 8d2e part B (the banks): the four banks of each bound player are entries of the same store under the keys
// `BankKey(slot, bank)` (above the world range). A bank is BOUND while the player object is the occupant of some
// `Main.player[slot]` (found by occupancy: `whoAmI` is not set at every assign site); its key is the slot, its occupant is the
// player's `PortPlayerId` (a per-instance id from the constructor, rewriter mode `bank-handle`). `_bankOccupant` mirrors the
// occupant id the store holds for each bank: `BindBanks` (run before every native walk segment and at each tick end) re-assigns a
// bank in full when the occupant changed (a replaced Main.player[i]: the old occupant's rows never reach the new one) and removes
// the banks of empty slots. Unbound banks (previews, clones, temporaries) are purely managed.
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
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_chest_can_destroy(int x, int y);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_chest_info(int index, ChestInfoC* info);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_chest_get_item(int index, int slot, NativeItemRecord* record, byte* present);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_chest_get_name(int index, char* name, int cap);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_dirty_count(int index);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_take_dirty(int index, int* slots, int cap);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_chest_native_set_item(int index, int slot, NativeItemRecord* record, byte present);

	internal const int WorldChests = 8000;
	internal const int MaxItems = 200;
	internal const int NameLen = 20;
	/// Player slots that can hold banks (the native walk's `PlayerSlots`), and banks per player.
	internal const int BankSlots = 255, Banks = 4;

	/// The store key of bank `bank` (0 piggy, 1 safe, 2 defender's forge, 3 void vault) of slot `slot` (chest_store.rs `bank_key`).
	internal static int BankKey(int slot, int bank) => WorldChests + slot * Banks + bank;

	private static long _nextPlayerId;
	/// The per-instance id of a Player (the rewriter's field initializer): every `new Player()` takes the next one.
	internal static long NextPlayerId() => ++_nextPlayerId;

	/// The occupant id the store holds for each bank (`slot * 4 + bank`); 0 = no entry.
	private static readonly long[] _bankOccupant = new long[BankSlots * Banks];

	/// `trs_chest_info` fields (the Rust `ChestInfoC`, 32 bytes).
	[StructLayout(LayoutKind.Sequential)]
	internal struct ChestInfoC
	{
		public int X, Y, MaxItems, Flags, NameLen, Present;
		public uint Epoch;
		public int Dirty;
	}

	/// Plan 70 8d2e part A (save race): the save thread (WorldFile.SaveChests, Chest.get_item) reads chests through Touch while the
	/// main thread flushes and binds them. Every entry point that touches the shared state below takes this lock; it is reentrant,
	/// so the nested calls (Touch -> ApplyNative, FlushAll -> Flush) are safe. The managed Item objects themselves are not locked.
	private static readonly object Gate = new object();

	private static int _state; // 0 not checked, 1 on, 2 off
	private static readonly HashSet<Chest> _borrowed = new HashSet<Chest>();
	private static readonly NativeItemRecord[] _rows = new NativeItemRecord[MaxItems];
	private static readonly byte[] _present = new byte[MaxItems];
	private static readonly char[] _name = new char[NameLen];
	private static readonly int[] _slots = new int[MaxItems];

	/// Counters for the census lines (plan 70 8d2e part A status).
	internal static long FlushedRows, FlushErrors, NativeApplied, NativeErrors, NativeWrites, Syncs;
	private static int _flushLogs;
	internal static readonly bool FlushLog = PortDiagEnv.Get("CHEST_FLUSH_LOG") == "1";

	// Negative tests of the census (census runs only; expect mismatches): CHEST_TEST_NOFLUSH=1 skips the managed-to-store
	// flush, CHEST_TEST_NOAPPLY=1 skips the store-to-managed apply.
	internal static readonly bool TestNoFlush = PortDiagEnv.Get("CHEST_TEST_NOFLUSH") == "1";
	internal static readonly bool TestNoApply = PortDiagEnv.Get("CHEST_TEST_NOAPPLY") == "1";

	/// The slot where this player object is the occupant of `Main.player`, or -1 (not bound).
	internal static int SlotOf(Player p)
	{
		if (p == null || Main.player == null) return -1;
		for (int s = 0; s < BankSlots; s++) if (Main.player[s] == p) return s;
		return -1;
	}

	/// For a bank chest: the slot and bank of its bound owner, true only while the owner is the occupant of a slot.
	internal static bool BankBound(Chest c, out int slot, out int bank)
	{
		slot = -1; bank = -1;
		if (c == null || !c.bankChest || c.PortBankOwner == null) return false;
		bank = -2 - c.index;
		if (bank < 0 || bank >= Banks) return false;
		slot = SlotOf(c.PortBankOwner);
		return slot >= 0;
	}

	/// The store key of a mirrored chest (a world chest's index, or the bank key of a bound bank), else -1.
	internal static int KeyOf(Chest c)
	{
		if (c == null) return -1;
		if (c.bankChest)
		{
			return BankBound(c, out int slot, out int bank) ? BankKey(slot, bank) : -1;
		}
		return Registered(c) ? c.index : -1;
	}

	internal static bool On
	{
		get
		{
			lock (Gate) { if (_state == 0) Init(); }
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
		lock (Gate)
		{
			if (!On) return;
			int key = KeyOf(c);
			if (key < 0) return;
			if (!TestNoApply && trs_chest_dirty_count(key) > 0) ApplyNative(c, key);
			_borrowed.Add(c);
		}
	}

	/// The handle's name setter: the chest is borrowed (the name is flushed with the rows).
	internal static void NameChanged(Chest c)
	{
		lock (Gate)
		{
			if (!On || KeyOf(c) < 0) return;
			_borrowed.Add(c);
		}
	}

	/// The item array was replaced or resized (`Chest.Resize`, the item setter): the store takes the whole chest.
	internal static void Replaced(Chest c)
	{
		lock (Gate)
		{
			if (!On) return;
			int key = KeyOf(c);
			if (key >= 0) FullSync(c, key);
		}
	}

	/// `Chest.Assign` (the registry now holds `chest`): the store entry is created or replaced with the full state.
	internal static void Assigned(Chest chest)
	{
		lock (Gate)
		{
			if (!On || !Registered(chest)) return;
			FullSync(chest, chest.index);
		}
	}

	/// `Chest.RemoveChest`: the entry and its coordinate key go (the store removes its own x and y).
	internal static void Removed(int index)
	{
		lock (Gate)
		{
			if (!On || index < 0 || index >= WorldChests) return;
			if (trs_chest_remove(index) != 0) FlushErrors++;
		}
	}

	/// `Chest.Clear`: every entry goes (the banks too); no chest is borrowed any more. The bank mirror is cleared, so
	/// `BindBanks` assigns every bound bank again.
	internal static void Cleared()
	{
		lock (Gate)
		{
			if (!On) return;
			_borrowed.Clear();
			Array.Clear(_bankOccupant, 0, _bankOccupant.Length);
			trs_chest_reset();
		}
	}

	/// Flushes every borrowed chest into the store (managed to native). Called at each tick end and by the census.
	internal static void FlushAll()
	{
		lock (Gate)
		{
			// A6 evidence (CHEST_FLUSH_LOG=1): the first three flush calls, with the borrowed count before each. The first call of a
			// run is the one after WorldFile.LoadWorld (rewriter mode chest-load-flush); a borrowed count of 0 at the first tick
			// shows the load already made the store current.
			if (FlushLog && On && _flushLogs < 3)
			{
				_flushLogs++;
				Console.WriteLine("[CHEST] flush call " + _flushLogs + ": borrowed " + _borrowed.Count + ", rows changed so far " + FlushedRows);
			}
			if (!On || _borrowed.Count == 0 || TestNoFlush) return;
			var list = new List<Chest>(_borrowed);
			_borrowed.Clear();
			foreach (Chest c in list)
			{
				int key = KeyOf(c);
				if (key >= 0) Flush(c, key);
			}
		}
	}

	/// Plan 70 8d2e part B: binds the banks of every occupied slot (a bank whose occupant id differs from the store's gets a full
	/// assign; a slot with no occupant loses its banks). Negative switch `CHEST_TEST_NOBIND=1` skips it (the census fails).
	internal static readonly bool TestNoBind = PortDiagEnv.Get("CHEST_TEST_NOBIND") == "1";
	internal static int BoundPlayers, BankAssigns, BankRemoves;

	internal static void BindBanks()
	{
		lock (Gate)
		{
			if (!On || TestNoBind || Main.player == null) return;
			int bound = 0;
			for (int s = 0; s < BankSlots; s++)
			{
				Player p = Main.player[s];
				if (p == null)
				{
					for (int b = 0; b < Banks; b++)
					{
						if (_bankOccupant[s * Banks + b] == 0) continue;
						if (trs_chest_remove(BankKey(s, b)) == 0) BankRemoves++;
						_bankOccupant[s * Banks + b] = 0;
					}
					continue;
				}
				bound++;
				Chest[] banks = { p.bank, p.bank2, p.bank3, p.bank4 };
				for (int b = 0; b < Banks; b++)
				{
					long want = p.PortPlayerId;
					if (_bankOccupant[s * Banks + b] == want) continue;
					Chest c = banks[b];
					if (c.PortBankOwner != p) continue; // a bank that is not this player's: left alone
					if (AssignBank(c, s, b, BankKey(s, b))) _bankOccupant[s * Banks + b] = want;
				}
			}
			BoundPlayers = bound;
		}
	}

	/// The store entry of one bank is replaced with the bank's managed rows (no native rows survive: the managed side wins).
	private static bool AssignBank(Chest c, int slot, int bank, int key)
	{
		BankAssigns++;
		fixed (NativeItemRecord* rows = _rows)
		fixed (byte* present = _present)
		fixed (char* name = _name)
		{
			int n = Pack(c, rows, present, name, out int nameLen);
			int status = trs_chest_assign(key, 0, 0, FlagBank, n, rows, present, name, nameLen);
			if (status != 0) { FlushErrors++; return false; }
		}
		return true;
	}

	private const int FlagBank = 1;

	/// The occupant id the store holds for a bank (census).
	internal static long BankOccupant(int slot, int bank) => _bankOccupant[slot * Banks + bank];

	/// The bank's rows as the native store holds them must equal the managed rows at the native reads: called before each native
	/// walk segment (SimHost) and before a native read in the loot bridge. Binding first, then the borrowed chests' flush.
	internal static void BeforeNative()
	{
		lock (Gate)
		{
			if (!On) return;
			BindBanks();
			FlushAll();
		}
	}

	internal static void EndTick()
	{
		lock (Gate)
		{
			BindBanks();
			FlushAll();
		}
	}

	/// Plan 70 8d2e part F: `Chest.CanDestroyChest(x, y)` answered by the native store (`trs_chest_can_destroy`, 1 or 0). The
	/// caller calls BeforeNative once before a run of queries; this does not flush (the smart cursor oracle does it per lookup).
	internal static int CanDestroyNative(int x, int y) => trs_chest_can_destroy(x, y);

	/// Plan 70 8d2e part F (gap G2): `Chest.FindChest` answers from the native coordinate map only when `CHEST_FIND_NATIVE=1`
	/// (default OFF, so the default run is the managed body). The managed `_chestsByCoords` and the store's map are fed by the same
	/// Assign, Remove and Clear hooks, but that equality is not censused yet; the switch stays off until it is.
	internal static readonly bool FindNativeSwitch = PortDiagEnv.Get("CHEST_FIND_NATIVE") == "1";
	internal static bool FindNativeOn => FindNativeSwitch && On;
	/// The native answer (flush first, as every native chest read does): the index of the newest chest at (x, y), or -1.
	internal static int FindNative(int x, int y)
	{
		BeforeNative();
		return trs_chest_find(x, y);
	}

	/// A native write to one row (the rule of plan 70 8d2e (b): the managed changes are flushed first, then the native write
	/// is made; the managed getter applies it later). Census fixture and tests only in part A.
	internal static int NativeSet(int index, int slot, NativeItemRecord rec, byte present)
	{
		lock (Gate)
		{
			if (!On) return -1;
			FlushAll();
			NativeWrites++;
			return trs_chest_native_set_item(index, slot, &rec, present);
		}
	}

	private static void Flush(Chest c, int key)
	{
		// A bank whose occupant changed since the store took it is assigned in full (the old occupant's rows never reach it).
		if (c.bankChest && BankBound(c, out int slot, out int bank) && _bankOccupant[slot * Banks + bank] != c.PortBankOwner.PortPlayerId)
		{
			if (AssignBank(c, slot, bank, key)) _bankOccupant[slot * Banks + bank] = c.PortBankOwner.PortPlayerId;
			return;
		}
		// Pending native rows reach the managed objects before the rows are packed (a native write is never overwritten by a
		// stale managed row; Rust's put also refuses dirty rows).
		if (!TestNoApply && trs_chest_dirty_count(key) > 0) ApplyNative(c, key);
		int n;
		fixed (NativeItemRecord* rows = _rows)
		fixed (byte* present = _present)
		fixed (char* name = _name)
		{
			n = Pack(c, rows, present, name, out int nameLen);
			int changed = trs_chest_put(key, rows, present, n, name, nameLen);
			if (changed < 0) FlushErrors++;
			else FlushedRows += changed;
		}
	}

	private static void FullSync(Chest c, int key)
	{
		Syncs++;
		fixed (NativeItemRecord* rows = _rows)
		fixed (byte* present = _present)
		fixed (char* name = _name)
		{
			int n = Pack(c, rows, present, name, out int nameLen);
			// The item count can exceed the store's limit only if a mod adds more than 200 rows: the store refuses, and
			// the census reports the missing entry.
			int status = trs_chest_assign(key, c.x, c.y, c.bankChest ? 1 : 0, n, rows, present, name, nameLen);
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

	private static void ApplyNative(Chest c, int key)
	{
		int n;
		fixed (int* slots = _slots)
		{
			n = trs_chest_take_dirty(key, slots, MaxItems);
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
				if (s < 0 || s >= arr.Length || trs_chest_get_item(key, s, &rec, &pres) != 0)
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
	private static long _banksCompared, _bankRowsCompared, _bankNonEmptyCompared, _boundPlayersMax, _bankMismatches;
	private static long _fixtureSwaps, _fixtureNative, _fixtureNames, _fixtureFieldWrites;
	private static long _bankFixtureManaged, _bankFixtureNative, _occupantSteps;
	private static int _occupantSlot = -1;
	private static Player _occupantA;
	private static string _firstMismatch;

	internal static void EndTick(long tick)
	{
		if (!On) return;
		_ticks++;
		if (Fixture && ChestBridge.On && tick % 100 == 50) RunFixture(tick);
		if (Fixture && ChestBridge.On && tick % 100 == 50) RunOccupantFixture(tick);
		ChestBridge.BindBanks();
		ChestBridge.FlushAll();
		Compare(tick);
	}

	private static void Mismatch(int index, string what)
	{
		_mismatches++;
		if (index >= ChestBridge.WorldChests) _bankMismatches++;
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
		// Plan 70 8d2e part B: the banks of every occupied slot (bound players) against the store, and the banks of empty
		// slots (no entry may remain). Keys are ChestBridge.BankKey(slot, bank).
		long banks = 0, bankRowsN = 0, bankNonEmpty = 0, boundNow = 0, managedBanks = 0;
		for (int sl = 0; sl < ChestBridge.BankSlots; sl++)
		{
			Player p = Main.player[sl];
			bool isBound = p != null && ChestBridge.SlotOf(p) == sl;
			if (isBound) boundNow++;
			Chest[] bks = p == null ? null : new[] { p.bank, p.bank2, p.bank3, p.bank4 };
			for (int b = 0; b < ChestBridge.Banks; b++)
			{
				int key = ChestBridge.BankKey(sl, b);
				ChestBridge.ChestInfoC binfo;
				int bst = ChestBridge.trs_chest_info(key, &binfo);
				if (!isBound || bks[b] == null || bks[b].PortBankOwner != p)
				{
					if (bst == 0) Mismatch(key, "bank entry of slot " + sl + " without a bound player");
					continue;
				}
				managedBanks++;
				if (bst != 0) { Mismatch(key, "bound bank without store entry (status " + bst + ")"); continue; }
				banks++;
				Item[] barr = bks[b].item; // the handle
				if (ChestBridge.BankOccupant(sl, b) != p.PortPlayerId) Mismatch(key, "store occupant is not the bound player");
				if (binfo.MaxItems != barr.Length) Mismatch(key, "bank maxItems " + binfo.MaxItems + " vs " + barr.Length);
				for (int j = 0; j < barr.Length; j++)
				{
					NativeItemRecord sr = default, mr = default;
					byte sp;
					if (ChestBridge.trs_chest_get_item(key, j, &sr, &sp) != 0) { Mismatch(key, "bank row " + j + " unreadable"); continue; }
					Item it = barr[j];
					byte mp = (byte)(it == null ? 0 : 1);
					bankRowsN++;
					if (sp != mp) { Mismatch(key, "bank row " + j + " presence " + sp + " vs " + mp); continue; }
					if (it == null) continue;
					ItemRecordBridge.Pack(it, ref mr);
					if (it.stack > 0) bankNonEmpty++;
					string d = ItemRecordBridge.FirstDifference(&sr, &mr);
					if (d != null) Mismatch(key, "bank row " + j + " " + d);
				}
			}
		}
		long storeCount = ChestBridge.trs_chest_count();
		long managed = 0;
		for (int i = 0; i < ChestBridge.WorldChests; i++) if (Main.chest[i] != null) managed++;
		managed += managedBanks;
		if (storeCount != managed) Mismatch(-1, "entry count store " + storeCount + " vs managed " + managed);
		_chestsCompared += chests;
		_rowsCompared += rows;
		_nonEmptyCompared += nonEmpty;
		if (chests > _maxChests) _maxChests = chests;
		_banksCompared += banks;
		_bankRowsCompared += bankRowsN;
		_bankNonEmptyCompared += bankNonEmpty;
		_boundPlayersMax = Math.Max(_boundPlayersMax, boundNow);
		if (tick % 600 == 0 || tick == 1 || _ticks == 1)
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
		// Banks (part B): every bound player's piggy bank and void vault: a managed swap and field write, and a native write.
		for (int sl = 0; sl < ChestBridge.BankSlots; sl++)
		{
			Player p = Main.player[sl];
			if (p == null || ChestBridge.SlotOf(p) != sl) continue;
			foreach (int b in new[] { 0, 3 })
			{
				Chest bc = b == 0 ? p.bank : p.bank4;
				Item[] barr = bc.item;
				if (barr.Length < 3) continue;
				if (barr[0] != null && barr[1] != null && (barr[0].type != barr[1].type || barr[0].stack != barr[1].stack))
				{
					Item t = barr[0]; barr[0] = barr[1]; barr[1] = t;
					_bankFixtureManaged++;
				}
				// The managed write goes to row 3, the native write to row 2: a native write to the same row would overwrite a
				// managed write that was never flushed, and hide the NOFLUSH negative test.
				// Bank rows are empty Item objects (stack 0), not null: an empty row takes the write.
				if (barr[3] == null || barr[3].stack <= 0) { barr[3] = new Item(); barr[3].SetDefaults(ItemID.Wood); barr[3].stack = 3; }
				else if (barr[3].stack > 1) barr[3].stack--;
				_bankFixtureManaged++;
				int key = ChestBridge.BankKey(sl, b);
				NativeItemRecord brec;
				byte bpres;
				if (ChestBridge.trs_chest_get_item(key, 2, &brec, &bpres) == 0)
				{
					brec.stack = brec.stack + 1;
					if (ChestBridge.NativeSet(key, 2, brec, 1) == 0) _bankFixtureNative++;
				}
			}
		}
	}

	/// Plan 70 8d2e part B, the occupant test (census fixture runs only). Every slot holds a Player in vanilla, so the test takes an
	/// inactive occupant O of slot f: step 1 puts A (with rows in its safe) in f, step 2 replaces A by an empty B (the store must hold
	/// B's banks, not A's rows), step 3 puts O back (the store must hold O's banks again). Each step is checked by the census of
	/// the same tick. Negative switch CHEST_TEST_NOBIND=1 makes the census fail here.
	private static Player _occupantOriginal;
	private static void RunOccupantFixture(long tick)
	{
		if (_occupantSteps >= 3) return;
		if (_occupantSlot < 0)
		{
			for (int sl = 1; sl < ChestBridge.BankSlots; sl++)
			{
				if (Main.player[sl] != null && !Main.player[sl].active) { _occupantSlot = sl; break; }
			}
			if (_occupantSlot < 0) return;
			_occupantOriginal = Main.player[_occupantSlot];
		}
		int f = _occupantSlot;
		_occupantSteps++;
		if (_occupantSteps == 1)
		{
			_occupantA = new Player();
			_occupantA.whoAmI = f;
			Main.player[f] = _occupantA;
			Item[] arr = _occupantA.bank2.item;
			arr[0] = new Item(); arr[0].SetDefaults(ItemID.Wood); arr[0].stack = 9;
		}
		else if (_occupantSteps == 2)
		{
			Player b = new Player();
			b.whoAmI = f;
			Main.player[f] = b;
		}
		else
		{
			Main.player[f] = _occupantOriginal;
		}
		Console.WriteLine("[BANK] occupant fixture step " + _occupantSteps + " at tick " + tick + " (slot " + f + ")");
	}

	internal static void Report()
	{
		if (!On) return;
		Console.WriteLine("[CHEST] census: ticks " + _ticks + ", chests compared " + _chestsCompared + " (max per tick " + _maxChests + "), rows compared " + _rowsCompared + ", non-empty items compared " + _nonEmptyCompared + ", mismatches " + _mismatches + (_firstMismatch == null ? "" : " first=\"" + _firstMismatch + "\""));
		Console.WriteLine("[CHEST] flush: rows changed " + ChestBridge.FlushedRows + ", syncs " + ChestBridge.Syncs + ", native writes " + ChestBridge.NativeWrites + ", native rows applied " + ChestBridge.NativeApplied + ", errors flush " + ChestBridge.FlushErrors + " native " + ChestBridge.NativeErrors);
		if (Fixture) Console.WriteLine("[CHEST] fixture: managed swaps " + _fixtureSwaps + ", in-place field writes " + _fixtureFieldWrites + ", renames " + _fixtureNames + ", native writes " + _fixtureNative);
		Console.WriteLine("[BANK] census: players bound (max) " + _boundPlayersMax + ", banks compared " + _banksCompared + ", rows compared " + _bankRowsCompared + ", non-empty items compared " + _bankNonEmptyCompared + ", mismatches " + _bankMismatches + " (bank keys; all mismatches " + _mismatches + ")");
		Console.WriteLine("[BANK] binds: assigns " + ChestBridge.BankAssigns + ", removes " + ChestBridge.BankRemoves + ", occupant steps " + _occupantSteps + (Fixture ? ", fixture managed writes " + _bankFixtureManaged + ", native writes " + _bankFixtureNative : ""));
	}
}
