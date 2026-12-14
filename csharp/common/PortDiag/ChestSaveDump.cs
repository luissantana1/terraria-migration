using System;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using Terraria.IO;

namespace Terraria.PortDiag;

// Plan 70 8d2e part A5 (test only; off unless CHEST_SAVE_TICK=N is set). At the end of tick N, after the chest census, the
// world chests are written by WorldFile.SaveChests into a MemoryStream (no file is written by the game, no save is made). The
// log gets the byte count and SHA-256 (`[CHEST-SAVE]`); CHEST_SAVE_OUT=<path> also writes the bytes to that path.
//
// CHEST_SAVE_FIXTURE=1 changes rows before the dump, so the compare is not vacuous: the first 20 world chests with a
// non-empty row get that row's stack +1 through the store (`trs_chest_native_set_item`, store on) or directly on the managed
// item (store off). Both arms end with the same managed rows, so the bytes must be equal. CHEST_TEST_NOAPPLY=1 (the census's
// negative switch: the handle does not apply native rows) must make them differ.
internal static unsafe class ChestSaveDump
{
	private static readonly long Tick = ParseTick(PortDiagEnv.Get("CHEST_SAVE_TICK"));
	private static readonly bool Fixture = PortDiagEnv.Get("CHEST_SAVE_FIXTURE") == "1";
	private static readonly string OutPath = PortDiagEnv.Get("CHEST_SAVE_OUT");
	private static bool _done;

	private static long ParseTick(string s)
	{
		long v;
		return long.TryParse(s, out v) ? v : 0;
	}

	internal static void EndTick(long tick)
	{
		if (Tick <= 0 || _done || tick < Tick) return; // the first tick at or after CHEST_SAVE_TICK
		_done = true;
		int changed = Fixture ? ApplyFixture() : 0;
		byte[] bytes;
		int count;
		using (MemoryStream ms = new MemoryStream())
		{
			BinaryWriter bw = new BinaryWriter(ms, Encoding.UTF8, true);
			count = WorldFile.SaveChests(bw);
			bw.Flush();
			bytes = ms.ToArray();
		}
		string hash;
		using (SHA256 sha = SHA256.Create())
		{
			hash = BitConverter.ToString(sha.ComputeHash(bytes)).Replace("-", "").ToLowerInvariant();
		}
		if (!string.IsNullOrEmpty(OutPath)) File.WriteAllBytes(OutPath, bytes);
		Console.WriteLine("[CHEST-SAVE] tick " + tick + ": store " + (ChestBridge.On ? "on" : "off") + ", fixture " + (Fixture ? "on" : "off")
			+ ", changed rows " + changed + ", chests " + count + ", bytes " + bytes.Length + ", sha256 " + hash
			+ (string.IsNullOrEmpty(OutPath) ? "" : ", out " + OutPath));
	}

	// The same logical change in both arms: a native write when the store is on, the managed write when it is off.
	private static int ApplyFixture()
	{
		int changed = 0, touched = 0;
		for (int i = 0; i < ChestBridge.WorldChests && touched < 20; i++)
		{
			Chest c = Main.chest[i];
			if (c == null || c.bankChest) continue;
			Item[] arr = c.item; // the handle (applies pending native rows first)
			int j = -1;
			for (int k = 0; k < arr.Length; k++) if (arr[k] != null && arr[k].stack > 0 && arr[k].stack < 9998) { j = k; break; }
			if (j < 0) continue;
			touched++;
			if (ChestBridge.On)
			{
				NativeItemRecord rec;
				byte pres;
				if (ChestBridge.trs_chest_get_item(i, j, &rec, &pres) != 0 || pres == 0) continue;
				rec.stack = rec.stack + 1;
				if (ChestBridge.NativeSet(i, j, rec, 1) == 0) changed++;
			}
			else
			{
				arr[j].stack = arr[j].stack + 1;
				changed++;
			}
		}
		return changed;
	}
}
