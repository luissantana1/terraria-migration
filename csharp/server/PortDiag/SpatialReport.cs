using System;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

// Platform step 2 (PLATFORM_ARCHITECTURE §4.5): the projectile × NPC spatial filter's counters at exit. SPATIAL_HASH=1
// visits only the grid's candidates in the native PvE damage scan; SPATIAL_HASH_SHADOW=1 checks the grid against the
// full scan ("missed" must be 0).
internal static class SpatialReport
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_projectile_spatial_stats(out ulong scans, out ulong visited, out ulong missed);

	internal static void Report()
	{
		bool live = Environment.GetEnvironmentVariable("SPATIAL_HASH") == "1", shadow = Environment.GetEnvironmentVariable("SPATIAL_HASH_SHADOW") == "1";
		if (!live && !shadow) return;
		if (trs_projectile_spatial_stats(out ulong scans, out ulong visited, out ulong missed) != 0) return;
		Console.WriteLine("[SPATIAL] " + (shadow ? "shadow" : "live") + ": rect-only scans " + scans + ", " + (shadow ? "intersecting NPCs " : "candidates visited ") + visited + ", missed " + missed);
	}
}
