using System;

namespace Terraria.PortDiag;

// Plan 72 10b-8 counter hook: the host side of rust/crates/terraria_rs/src/player/nested.rs. The nested driver runs a hooked entry inside the
// Update pump without going through the entry's C# wrapper, so the wrapper's switches and counters are mirrored here: the host tells the
// driver which nested entries it would take natively (the same test as `Wants` / `TryEntry`: PLAYER_LIVE, the global switch, the entry's
// route, startup ready) before every Update, reads the driver's per-entry completions and failures into the per-entry counters, and logs
// the first failure of an entry once. A disabled entry takes the old CALL path, whose wrapper counts it as before.
internal static unsafe partial class PlayerBridge
{
	[System.Runtime.InteropServices.DllImport("terraria_rs", CallingConvention = System.Runtime.InteropServices.CallingConvention.Cdecl)] private static extern int trs_player_nested_allow(int entry, int allowed);
	[System.Runtime.InteropServices.DllImport("terraria_rs", CallingConvention = System.Runtime.InteropServices.CallingConvention.Cdecl)] private static extern int trs_player_nested_counts(int entry, long* runs, long* fails);
	[System.Runtime.InteropServices.DllImport("terraria_rs", CallingConvention = System.Runtime.InteropServices.CallingConvention.Cdecl)] private static extern int trs_player_nested_take_failure();

	/// The entries the driver runs (rust nested.rs users): the movement entries, regen, dead, ghost, the frame entries.
	private static readonly int[] NestedEntries = { 96, 112, 128, 160, 161, 576, 611, 612, 928, 929 };
	private static readonly sbyte[] _nestedAllowed = new sbyte[NestedEntries.Length]; // 0 unknown, 1 allowed, 2 refused

	/// Called at the start of every native Update: pushes a changed switch, logs new nested failures.
	private static void SyncNested()
	{
		for (int k = 0; k < NestedEntries.Length; k++)
		{
			int e = NestedEntries[k];
			bool allowed = PortDiagEnv.PlayerLive && !_updateOff && Routed(e);
			sbyte want = (sbyte)(allowed ? 1 : 2);
			if (_nestedAllowed[k] != want)
			{
				_nestedAllowed[k] = want;
				trs_player_nested_allow(e, allowed ? 1 : 0);
			}
		}
		int failed;
		while ((failed = trs_player_nested_take_failure()) >= 0)
		{
			if (_failedEntries.Add(failed))
				Console.WriteLine("[PLAYER] native nested entry " + failed + " failed in the Update pump; the old CALL path (record restored, " + "the wrapper) ran (logged once per entry)");
		}
	}

	/// The driver's completions of `entry` (the per-entry native count adds them).
	internal static long NestedRuns(int entry)
	{
		long runs = 0, fails = 0;
		if (entry >= 0 && entry < 1024 && Rust.Available()) trs_player_nested_counts(entry, &runs, &fails);
		return runs;
	}

	internal static long NestedFailures(int entry)
	{
		long runs = 0, fails = 0;
		if (entry >= 0 && entry < 1024 && Rust.Available()) trs_player_nested_counts(entry, &runs, &fails);
		return fails;
	}
}
