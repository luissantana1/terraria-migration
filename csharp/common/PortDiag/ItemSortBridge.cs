using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using Terraria.ID;
using Terraria.Localization;

namespace Terraria.PortDiag;

// Plan 70 8d2e E2-3 (decision 47): the startup push of the item names for the native sort (`trs_item_sort_names_push`). The
// native sort tables (netDefaults, white lists) are built in Rust from the native lookups and the registry, so the only data
// pushed is the names (`Lang.GetItemNameValue(type)`, types 0..ItemID.Count, UTF-8, back to back, with the offsets).
// The push runs once, before the first chest button entry (Lang's name cache is filled by the loader; the bridge comes up
// before that). A second push would replace the first; this class never pushes twice.
internal static unsafe class ItemSortBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_item_sort_names_push(int count, byte* blob, int blobLen, int* offsets, int offsetsLen);

	private static bool _namesPushed;

	/// Host sort runs (CALL 866 op 9, `ItemSorting.SortChest`): the native sort declined to them. Read by the battery.
	internal static int HostRuns;

	/// Host inventory sort runs (CALL 866 op 11, `SLOT_FX_SORT_INVENTORY`, plan 70 8d4c): the native inventory sort declined to them.
	/// Read by the inventory battery (InventorySortBattery.cs).
	internal static int InvHostRuns;

	/// The sound ids the player pump plays, while the inventory battery sets this list (null otherwise). Native sounds only.
#pragma warning disable CS0649 // set by the server's inventory battery only
	internal static System.Collections.Generic.List<int> SoundLog;
#pragma warning restore CS0649

	internal static void NoteSound(int id)
	{
		System.Collections.Generic.List<int> log = SoundLog;
		if (log != null) log.Add(id);
	}

	/// Pushes the names once. Returns true when the names are in Rust (now or before). A failed push is retried next time.
	internal static bool EnsureNames()
	{
		if (_namesPushed) return true;
		int count = ItemID.Count;
		var blob = new MemoryStream();
		int[] offsets = new int[count + 1];
		for (int t = 0; t < count; t++)
		{
			offsets[t] = (int)blob.Length;
			byte[] b = Encoding.UTF8.GetBytes(Lang.GetItemNameValue(t) ?? "");
			blob.Write(b, 0, b.Length);
		}
		offsets[count] = (int)blob.Length;
		byte[] bytes = blob.ToArray();
		int rc;
		fixed (byte* bp = bytes.Length == 0 ? new byte[1] : bytes)
		fixed (int* op = offsets)
		{
			rc = trs_item_sort_names_push(count, bp, bytes.Length, op, offsets.Length);
		}
		if (rc != 0)
		{
			Console.WriteLine("[SORT] names push rejected (" + rc + "): the native sort declines to the host sort");
			return false;
		}
		_namesPushed = true;
		return true;
	}
}
