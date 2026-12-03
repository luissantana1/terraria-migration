using System;
using System.Linq;
using Terraria.GameContent.Items;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Plans/59 D1 sweep (a), defaults: every item type's SetDefaults, managed against the native run (ItemDefaultsBridge).
// Both start from `new Item()`; the record (every field but the native-only extension slot), the variant and the sound
// are compared. Runs from ItemRecordBridge.SelfCheck when ITEM_DEFAULTS_SWEEP=1, once, and prints one summary line.
internal static unsafe class ItemDefaultsSweep
{
	private static bool _ran;

	internal static void RunIfRequested()
	{
		if (_ran || Environment.GetEnvironmentVariable("ITEM_DEFAULTS_SWEEP") != "1") return;
		_ran = true;
		Run();
	}

	internal static void Run()
	{
		int checkedCount = 0, errors = 0, mismatches = 0;
		string first = null, firstError = null;
		UnifiedRandom rand = Main.rand;
		int[] saved = new int[56];
		bool haveRng = UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved);
		UnifiedRandomBridge.BeginSuppressed();
		try
		{
			for (int t = 1; t < ItemID.Count; t++)
			{
				Item managed = new Item();
				managed.SetDefaults(t);
				Item native = new Item();
				if (!ItemDefaultsBridge.SetDefaults(native, t, null, out int code))
				{
					errors++;
					if (firstError == null) firstError = "type " + t + " native code " + code;
					continue;
				}
				checkedCount++;
				NativeItemRecord a = default, b = default;
				ItemRecordBridge.Pack(managed, ref a);
				ItemRecordBridge.Pack(native, ref b);
				string diff = ItemRecordBridge.FirstDifference(&a, &b);
				string why = diff;
				if (diff == null && managed.Variant != native.Variant) why = "variant";
				if (diff == null && !ReferenceEquals(managed.UseSound, native.UseSound)) why = "sound";
				if (diff == null && managed.color != native.color) why = "color";
				if (why != null)
				{
					mismatches++;
					if (first == null) first = "type " + t + " " + why;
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
		Console.WriteLine("[ITEM] defaults sweep: types " + checkedCount + ", errors " + errors + ", mismatches " + mismatches
			+ (first != null ? ", first mismatch " + first : "") + (firstError != null ? ", first error " + firstError : ""));
		RunWorldVariants();
	}

	// ABI 36 G5 (D8): the world conditions and the explicit variant argument. Every type under the 16 combinations of
	// Main.remixWorld, getGoodWorld, skyblockWorld and infectedSeed (Mechdusa is remix && getGoodWorld), with no variant
	// argument; the variant-eligible types also with each of the five variants as the argument. The flags are restored.
	private static void RunWorldVariants()
	{
		int cases = 0, errors = 0, mismatches = 0, chosen = 0;
		string first = null, firstError = null;
		bool remix = Main.remixWorld, good = Main.getGoodWorld, sky = Main.skyblockWorld, infected = Main.infectedSeed;
		ItemVariant[] args = { null, ItemVariants.StrongerVariant, ItemVariants.WeakerVariant, ItemVariants.RebalancedVariant,
			ItemVariants.EnabledVariant, ItemVariants.DisabledBossSummonVariant };
		UnifiedRandom rand = Main.rand;
		int[] saved = new int[56];
		bool haveRng = UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved);
		UnifiedRandomBridge.BeginSuppressed();
		try
		{
			for (int mask = 0; mask < 16; mask++)
			{
				Main.remixWorld = (mask & 1) != 0;
				Main.getGoodWorld = (mask & 2) != 0;
				Main.skyblockWorld = (mask & 4) != 0;
				Main.infectedSeed = (mask & 8) != 0;
				for (int t = 1; t < ItemID.Count; t++)
				{
					bool eligible = ItemVariants.GetVariants(t).Any();
					for (int a = 0; a < (eligible ? args.Length : 1); a++)
					{
						cases++;
						Item managed = new Item();
						managed.SetDefaults(t, args[a]);
						Item native = new Item();
						if (!ItemDefaultsBridge.SetDefaults(native, t, args[a], out int code))
						{
							errors++;
							if (firstError == null) firstError = "type " + t + " mask " + mask + " arg " + a + " native code " + code;
							continue;
						}
						if (managed.Variant != null) chosen++;
						NativeItemRecord x = default, y = default;
						ItemRecordBridge.Pack(managed, ref x);
						ItemRecordBridge.Pack(native, ref y);
						string why = ItemRecordBridge.FirstDifference(&x, &y);
						if (why == null && managed.Variant != native.Variant) why = "variant";
						if (why == null && !ReferenceEquals(managed.UseSound, native.UseSound)) why = "sound";
						if (why == null && managed.color != native.color) why = "color";
						if (why != null)
						{
							mismatches++;
							if (first == null) first = "type " + t + " mask " + mask + " arg " + a + " " + why;
						}
					}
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
			Main.remixWorld = remix; Main.getGoodWorld = good; Main.skyblockWorld = sky; Main.infectedSeed = infected;
			UnifiedRandomBridge.EndSuppressed();
			if (haveRng) UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
		}
		Console.WriteLine("[ITEM] variant sweep: cases " + cases + ", with a variant " + chosen + ", errors " + errors + ", mismatches " + mismatches
			+ (first != null ? ", first mismatch " + first : "") + (firstError != null ? ", first error " + firstError : ""));
	}
}
