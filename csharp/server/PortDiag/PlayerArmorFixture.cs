// ABI 34 unit 31 per-type differential (plans/player-abi34-brief.md, "Unit 31 phase 1: per-type differential").
//
// PLAYER_ARMOR_FIXTURE=1 runs once, at census build time, before any tick. For each family-1 type it equips the item on a
// scratch player and runs GrantArmorBenefits twice from the same record: once through the managed body
// (GrantArmorBenefitsCSharp, reached by reflection, so the wrapper is bypassed), and once through the wrapper, which runs the
// native path when Rust takes the call. The two resulting records are compared byte for byte. The scratch player is not a
// tick participant; the census's synthetic player is never touched. Fixture apparatus: nothing in the game reads its output.
using System;
using System.Reflection;
using Terraria;

namespace Terraria.PortDiag;

internal static unsafe class PlayerArmorFixture
{
	internal static void Run()
	{
		var managedBody = typeof(Player).GetMethod("GrantArmorBenefitsCSharp", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
		var wrapper = typeof(Player).GetMethod("GrantArmorBenefits", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
		if (managedBody == null || wrapper == null) { Console.WriteLine("[ARMOR-FIXTURE] methods not found"); return; }
		int same = 0, differ = 0, notNative = 0, unchanged = 0;
		for (int i = 0; ; i++)
		{
			int type = PlayerBridge.ArmorFamilyTypeAt(i);
			if (type == 0) break;
			var p = new Player();
			p.whoAmI = 0;
			var item = new Item();
			item.SetDefaults(type);
			p.armor[0] = item;
			NativePlayerRecord before = default, managedAfter = default, nativeAfter = default;
			PlayerBridge.Pack(p, ref before);
			managedBody.Invoke(p, new object[] { item });
			PlayerBridge.Pack(p, ref managedAfter);
			bool changed = false;
			{ byte* x = (byte*)&before, y = (byte*)&managedAfter; for (int k = 0; k < sizeof(NativePlayerRecord); k++) if (x[k] != y[k]) { changed = true; break; } }
			PlayerBridge.Apply(p, ref before);
			long nativeBefore = PlayerBridge.NativeCalls(PlayerEntry.GrantArmorBenefits);
			wrapper.Invoke(p, new object[] { item });
			long nativeRan = PlayerBridge.NativeCalls(PlayerEntry.GrantArmorBenefits) - nativeBefore;
			PlayerBridge.Pack(p, ref nativeAfter);
			int diff = -1;
			byte* a = (byte*)&managedAfter, b = (byte*)&nativeAfter;
			for (int k = 0; k < sizeof(NativePlayerRecord); k++) if (a[k] != b[k]) { diff = k; break; }
			if (nativeRan == 0) notNative++;
			if (diff < 0) same++; else differ++;
			if (!changed) unchanged++;
			Console.WriteLine("[ARMOR-FIXTURE] type=" + type + " nativeRan=" + nativeRan + " managedChangedRecord=" + (changed ? "yes" : "no") + " recordEqual=" + (diff < 0 ? "yes" : "no")
				+ (diff < 0 ? "" : " firstDiffByte=" + diff));
		}
		Console.WriteLine("[ARMOR-FIXTURE] summary same=" + same + " differ=" + differ + " notNative=" + notNative + " managedChangedNothing=" + unchanged);
	}
}
