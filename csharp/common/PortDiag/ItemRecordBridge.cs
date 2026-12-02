using System;
using System.Runtime.InteropServices;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Plan 58 decision 3 (N33-001): the hand-written half of ItemRecordBridge. The generated half (ItemRecord.g.cs, from
// tools/gen-item-record.py) has NativeItemRecord, Pack, Apply and RecordLayout; this file checks them at startup, the way
// PlayerBridge.RecordSelfCheck checks the player record:
//   1. layout: trs_item_record_layout reports the same size and field count;
//   2. round trip: Pack -> Apply -> Pack of a few SetDefaults items is byte-identical;
//   3. mapping: a record filled with a distinct value per field survives Apply -> Pack on a fresh item, which catches a
//      field packed from one member and applied to another;
//   4. new item: ItemRecord::new_item() (the declaration initializers, Rust) equals a packed `new Item()`.
// Shared with the Item module (module 7) later; the player module runs it from PlayerBridge.Ready.
internal static unsafe partial class ItemRecordBridge
{
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_record_layout(out int recordSize, out int recordFields);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_record_new_item(NativeItemRecord* record);

	private static int _checked = -1;

	/// True when the native item record matches this one; prints one `[ITEM] record self-check` line the first time.
	internal static bool SelfCheck()
	{
		if (_checked >= 0) return _checked == 1;
		_checked = 0;
		if (trs_item_record_layout(out int size, out int fields) != 0 || size != sizeof(NativeItemRecord) || fields != RecordFieldCount)
		{
			Console.WriteLine("[ITEM] record layout mismatch: native=" + size + "/" + fields + " managed=" + sizeof(NativeItemRecord) + "/" + RecordFieldCount);
			return false;
		}
		UnifiedRandom rand = Main.rand;
		int[] saved = new int[56];
		bool haveRng = UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved);
		string roundTrip = "same", mapping = "?", fresh = "?";
		bool ok = false;
		UnifiedRandomBridge.BeginSuppressed();
		try
		{
			// A few kinds of item: air, a tool, a placeable block, a ranged weapon, a potion, a summon staff.
			foreach (int type in new[] { 0, ItemID.CopperPickaxe, ItemID.DirtBlock, ItemID.WoodenBow, ItemID.LesserHealingPotion, ItemID.SlimeStaff })
			{
				Item item = new Item();
				item.SetDefaults(type);
				NativeItemRecord a = default, b = default;
				Pack(item, ref a);
				Apply(item, ref a);
				Pack(item, ref b);
				string first = FirstDifference(&a, &b);
				if (first != null) { roundTrip = "differs for type " + type + " at " + first; break; }
			}
			NativeItemRecord noisy = default, back = default;
			FillDistinct(&noisy);
			Item target = new Item();
			Apply(target, ref noisy);
			Pack(target, ref back);
			string firstMap = FirstDifference(&noisy, &back);
			mapping = firstMap == null ? "same" : "differs at " + firstMap;
			NativeItemRecord native = default, managed = default;
			trs_item_record_new_item(&native);
			Pack(new Item(), ref managed);
			string firstNew = FirstDifference(&native, &managed);
			fresh = firstNew == null ? "same" : "differs at " + firstNew;
			ok = roundTrip == "same" && firstMap == null && firstNew == null && haveRng;
		}
		finally
		{
			UnifiedRandomBridge.EndSuppressed();
			if (haveRng) UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
		}
		Console.WriteLine("[ITEM] record self-check: " + RecordFieldCount + " fields, " + size + " bytes, round trip " + roundTrip + ", per-field mapping " + mapping + ", new Item() " + fresh + (haveRng ? "" : " (Main.rand not saved)"));
		_checked = ok ? 1 : 0;
		if (ok) ItemDefaultsSweep.RunIfRequested();
		if (ok) ItemValueSweep.RunIfRequested();
		if (ok) ItemPrefixSweep.RunIfRequested();
		if (ok) RecipeSweep.RunIfRequested();
		// ABI 38 (plan 59 step 4): the item pump's layout check and, under ITEM_PUMP_SELFCHECK=1, its self-check.
		if (ok) ItemBridge.Ready(); // its own result gates the item pump only, never the player's Ready
		return ok;
	}

	internal static string FirstDifference(NativeItemRecord* a, NativeItemRecord* b)
	{
		byte* x = (byte*)a, y = (byte*)b;
		for (int i = 0; i < sizeof(NativeItemRecord); i++)
		{
			if (x[i] == y[i]) continue;
			bool native = false, found = false;
			foreach (var f in RecordLayout)
			{
				if (i < f.Offset || i >= f.Offset + f.Size) continue;
				found = true;
				// A native-only field (the I36-002 extension slot) has no managed field: it is not compared.
				if (f.Kind == "native") { native = true; i = f.Offset + f.Size - 1; break; }
				return f.Name + " (byte " + (i - f.Offset) + ")";
			}
			if (native) continue;
			if (!found) return "byte " + i;
		}
		return null;
	}

	private static void FillDistinct(NativeItemRecord* r)
	{
		byte* bytes = (byte*)r;
		int k = 0;
		foreach (var f in RecordLayout)
		{
			byte* at = bytes + f.Offset;
			k++;
			switch (f.Kind)
			{
				case "bool": *at = (byte)(k % 3 == 0 ? 1 : 0); break;
				case "int1": *at = (byte)(k & 0x7F); break;
				case "int2": *(short*)at = (short)(k * 3); break;
				case "int4": *(int*)at = k * 7 + 1; break;
				case "int8": *(long*)at = k * 11L + 5; break;
				case "f4": *(float*)at = k * 0.5f + 0.25f; break;
				case "f8": *(double*)at = k * 0.25 + 0.125; break;
			}
		}
	}
}
