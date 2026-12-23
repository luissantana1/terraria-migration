using System;
using System.Runtime.InteropServices;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Plans/59 ABI 36 step 2c: Item.Prefix(want, out top) against trs_item_prefix (item/exports.rs), managed and native from the
// same record and the same Main.rand state. Every item type (1..ItemID.Count-1), every want (0, the roll wants -1..-4, and
// every explicit prefix id 1..PrefixID.Count-1), two RNG states. The compared results: the return value, the top-tier flag,
// the whole record after the call (damage, rarity, value, prefix, ...), and the RNG state after the call. A rarity grid
// (rare -12..13 on a sample of types, every explicit prefix) exercises the rarity step's thresholds and clamp. Runs from
// ItemRecordBridge.SelfCheck when ITEM_PREFIX_SWEEP=1, once, and prints one summary line per group.
internal static unsafe class ItemPrefixSweep
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_prefix(int want, int accessory, int vanity, uint inext, int* seed, NativeItemRecord* record, int* top, uint* outInext, int* outSeed);

	private static bool _ran;

	internal static void RunIfRequested()
	{
		if (_ran || Environment.GetEnvironmentVariable("ITEM_PREFIX_SWEEP") != "1") return;
		_ran = true;
		Run();
	}

	private static unsafe void Case(int want, NativeItemRecord baseRec, uint inext, int[] seedArray, ref int cases, ref int applied, ref int errors, ref int mismatches, ref string first, ref string firstError)
	{
		cases++;
		Item managed = new Item();
		ItemRecordBridge.Apply(managed, ref baseRec);
		UnifiedRandomBridge.WriteManagedState(Main.rand, inext, seedArray);
		ItemFxBridge.Off = true; // the reference is vanilla's body
		bool mRes = managed.Prefix(want, out bool mTop);
		ItemFxBridge.Off = false;
		int[] mArr = new int[56];
		UnifiedRandomBridge.ReadManagedState(Main.rand, out uint mInext, mArr);
		NativeItemRecord mRec = default;
		ItemRecordBridge.Pack(managed, ref mRec);

		NativeItemRecord nRec = baseRec;
		int nTop = 0;
		uint oInext = 0;
		int[] oArr = new int[56];
		int code;
		fixed (int* seedPtr = seedArray)
		fixed (int* oArrPtr = oArr)
		{
			code = trs_item_prefix(want, managed.accessory ? 1 : 0, managed.vanity ? 1 : 0, inext, seedPtr, &nRec, &nTop, &oInext, oArrPtr);
		}
		if (code < 0)
		{
			errors++;
			if (firstError == null) firstError = "want " + want + " type " + baseRec.type + " native code " + code;
			return;
		}
		if (mRes) applied++;
		string why = null;
		if ((code == 1) != mRes) why = "return";
		else if ((nTop == 1) != mTop) why = "top";
		else if (oInext != mInext) why = "rng.inext";
		else
		{
			for (int i = 0; i < 56; i++) if (oArr[i] != mArr[i]) { why = "rng.seed[" + i + "]"; break; }
		}
		if (why == null)
		{
			NativeItemRecord mr = mRec;
			why = ItemRecordBridge.FirstDifference(&mr, &nRec);
		}
		if (why != null)
		{
			mismatches++;
			if (first == null) first = "type " + baseRec.type + " want " + want + " " + why;
		}
	}

	internal static void Run()
	{
		if (!Rust.Available())
		{
			Console.WriteLine("[ITEM] prefix sweep: bridge down, not run");
			return;
		}
		UnifiedRandom rand = Main.rand;
		int[] saved = new int[56];
		bool haveRng = UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved);
		UnifiedRandomBridge.BeginSuppressed();
		int cases = 0, applied = 0, errors = 0, mismatches = 0, rarityCases = 0, rarityApplied = 0, rarityErrors = 0, rarityMismatches = 0;
		string first = null, firstError = null, rarityFirst = null, rarityFirstError = null;
		int types = 0;
		try
		{
			int prefixCount = PrefixID.Count;
			// Two RNG states, from fixed seeds (the managed generator's own state, so both sides start from the same words).
			uint[] states = new uint[2];
			int[][] arrays = new int[2][];
			for (int s = 0; s < 2; s++)
			{
				arrays[s] = new int[56];
				UnifiedRandomBridge.ReadManagedState(new UnifiedRandom(s == 0 ? 1 : 7919), out states[s], arrays[s]);
			}
			int[] wants = new int[5 + prefixCount - 1];
			wants[0] = 0; wants[1] = -1; wants[2] = -2; wants[3] = -3; wants[4] = -4;
			for (int p = 1; p < prefixCount; p++) wants[4 + p] = p;
			for (int t = 1; t < ItemID.Count; t++)
			{
				types++;
				Item baseItem = new Item();
				baseItem.SetDefaults(t);
				NativeItemRecord baseRec = default;
				ItemRecordBridge.Pack(baseItem, ref baseRec);
				foreach (int want in wants)
					for (int s = 0; s < 2; s++)
						Case(want, baseRec, states[s], arrays[s], ref cases, ref applied, ref errors, ref mismatches, ref first, ref firstError);
			}
			// Rarity grid: a sample of types (every 97th), each explicit prefix, rare -12..13.
			for (int t = 1; t < ItemID.Count; t += 97)
			{
				Item baseItem = new Item();
				baseItem.SetDefaults(t);
				for (int rare = -12; rare <= 13; rare++)
				{
					baseItem.rare = rare;
					NativeItemRecord baseRec = default;
					ItemRecordBridge.Pack(baseItem, ref baseRec);
					for (int p = 1; p < prefixCount; p++)
						Case(p, baseRec, states[0], arrays[0], ref rarityCases, ref rarityApplied, ref rarityErrors, ref rarityMismatches, ref rarityFirst, ref rarityFirstError);
				}
			}
		}
		catch (Exception e)
		{
			errors++;
			if (firstError == null) firstError = "exception " + e.GetType().Name + ": " + e.Message;
		}
		finally
		{
			UnifiedRandomBridge.EndSuppressed();
			if (haveRng) UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
		}
		Console.WriteLine("[ITEM] prefix sweep: types " + types + ", cases " + cases + ", applied " + applied + ", errors " + errors + ", mismatches " + mismatches
			+ (first != null ? ", first mismatch " + first : "") + (firstError != null ? ", first error " + firstError : ""));
		Console.WriteLine("[ITEM] prefix rarity sweep: cases " + rarityCases + ", applied " + rarityApplied + ", errors " + rarityErrors + ", mismatches " + rarityMismatches
			+ (rarityFirst != null ? ", first mismatch " + rarityFirst : "") + (rarityFirstError != null ? ", first error " + rarityFirstError : ""));
	}
}
