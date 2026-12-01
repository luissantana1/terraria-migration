using System;

namespace Terraria.PortDiag;

// Read-only accessors over PlayerBridge's per-entry counters for the client play test (csharp/client/PortDiag/PlayerPlaytest.cs,
// plans/58 gate D5). Nothing here changes a counter or a call.
internal static unsafe partial class PlayerBridge
{
	internal static long[] PlaytestEntryNative() => (long[])_native.Clone();
	internal static long[] PlaytestEntryManaged() => (long[])_managed.Clone();
	internal static long[] PlaytestEntryFailures() => (long[])_failures.Clone();
	internal static long[] PlaytestEntryThrown() => (long[])_thrown.Clone();
	internal static long[] PlaytestEntryDeclined() => (long[])_declined.Clone();
	internal static int PlaytestEntries => PlayerEntry.Slots;
	/// The unit a counter entry belongs to (16 entries per unit, see UnitNames).
	internal static string PlaytestUnitName(int entry) => entry / 16 < UnitNames.Length ? UnitNames[entry / 16] : "?";
}
