namespace Terraria.PortDiag;

// Read-only access for the client's scripted NPC play test (csharp/client/PortDiag/NpcPlaytest.cs): the per-AI-style
// counters RunAi keeps (NpcCensus.cs CensusCount/CensusFailure; they count in every NPC-live run, not only the census).
// Nothing here changes gameplay.
internal static unsafe partial class NpcBridge
{
	internal const int PlaytestStyles = 256;
	internal static long[] PlaytestNative() => (long[])_censusNative.Clone();
	internal static long[] PlaytestManaged() => (long[])_censusManaged.Clone();
	internal static long[] PlaytestFailures() => (long[])_censusFailures.Clone();
}
