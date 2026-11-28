namespace Terraria.PortDiag;

// Read-only access for the client's scripted NPC play test (csharp/client/PortDiag/NpcPlaytest.cs): the per-AI-style
// counters RunAi keeps (NpcCensus.cs CensusCount/CensusFailure; they count in every NPC-live run, not only the census),
// the per-entry counters of the update and spawn units (NpcUpdateBridge.cs / NpcSpawnBridge.cs, entries 0..239) and
// the one-call walk's summary line. Nothing here changes gameplay.
internal static unsafe partial class NpcBridge
{
	internal const int PlaytestStyles = 256;
	internal static long[] PlaytestNative() => (long[])_censusNative.Clone();
	internal static long[] PlaytestManaged() => (long[])_censusManaged.Clone();
	internal static long[] PlaytestFailures() => (long[])_censusFailures.Clone();
	internal const int PlaytestEntries = NpcEntry.Slots;
	internal static long[] PlaytestEntryNative() => (long[])_updNative.Clone();
	internal static long[] PlaytestEntryManaged() => (long[])_updManaged.Clone();
	internal static long[] PlaytestEntryFailures() => (long[])_updFailures.Clone();
	internal static string PlaytestWalk() => WalkSummary();
}
