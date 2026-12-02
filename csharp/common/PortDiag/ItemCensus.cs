using System;
using System.Diagnostics;

namespace Terraria.PortDiag;

// Plan 59 ABI 38 step 5: the world item census and the live route's timing. Measurement only (no behaviour change).
//
// ITEM_CENSUS=1 (or PLAYER_CENSUS=1, the census run) counts every WorldItem.UpdateItem and WorldItem.FindOwner call by
// phase: native (the pump ran it), managed (the managed body ran: the live route's fallback, or the route is off), and
// failures (the pump failed and the item was restored and run managed). Phases are read from the item's state before
// the call: shimmer (shimmer wet or shimmered), lava (lava wet), wet (wet), despawn (the despawn presentation types 75,
// 4143, 3822), recoverable (reserved for a player), drop (the rest); FindOwner counts as `owner`. Combining into nearby
// items is not a phase of its own (it is decided inside the call, so it shows in the drop phase).
//
// ITEM_TIMING=1 sums the time of the live route's pump calls (native and failed) and reports ms per tick, over the ticks
// with at least one pump call. Report: ItemCensus.Report, called from the oracle at exit.
internal static class ItemCensus
{
	internal const int Drop = 0, Shimmer = 1, Wet = 2, Lava = 3, Despawn = 4, Recoverable = 5, Owner = 6, Phases = 7;
	private static readonly string[] Names = { "drop", "shimmer", "wet", "lava", "despawn", "recoverable", "owner" };

	internal static readonly bool On = PortDiagEnv.Get("ITEM_CENSUS") == "1" || PortDiagEnv.Get("PLAYER_CENSUS") == "1";
	internal static readonly bool Timing = PortDiagEnv.Get("ITEM_TIMING") == "1";

	private static readonly long[] _native = new long[Phases], _managed = new long[Phases], _failures = new long[Phases];
	private static long _declined;
	private static double _ms;
	private static long _timedCalls, _timedTicks;
	private static ulong _lastTimedTick = ulong.MaxValue;

	/// The phase of a call, read before it runs. Owner calls are `owner`; physics calls are classified by the item.
	internal static int PhaseOf(bool owner, WorldItem w)
	{
		if (owner) return Owner;
		if (!On && !Timing) return Drop;
		if (w == null) return Drop;
		if (w.shimmerWet || w.shimmered) return Shimmer;
		if (w.lavaWet) return Lava;
		if (w.wet) return Wet;
		int t = w.inner.type;
		if (t == 75 || t == 4143 || t == 3822) return Despawn;
		if (w.playerIndexTheItemIsReservedFor != 255) return Recoverable;
		return Drop;
	}

	/// A call that the managed body runs (the route is off, or the pump failed or declined). Counted only in census runs.
	internal static void Managed(WorldItem w)
	{
		if (!On || ItemBridge.Checking) return;
		_managed[PhaseOf(false, w)]++;
	}

	/// A FindOwner call that the managed body runs.
	internal static void OwnerManaged()
	{
		if (!On || ItemBridge.Checking) return;
		_managed[Owner]++;
	}

	/// A pump call that was not run at all (the pump is not ready, or it is busy): counted as declined.
	internal static void Declined()
	{
		if (On && !ItemBridge.Checking) _declined++;
	}

	/// One pump call finished: `ok` for DONE, otherwise a failure (the caller restored the item and runs it managed).
	internal static void Ran(int phase, bool ok, ulong tick, long startTimestamp)
	{
		if (ItemBridge.Checking) return;
		if (On) { if (ok) _native[phase]++; else _failures[phase]++; }
		if (!Timing) return;
		_ms += (Stopwatch.GetTimestamp() - startTimestamp) * 1000.0 / Stopwatch.Frequency;
		_timedCalls++;
		if (tick != _lastTimedTick) { _lastTimedTick = tick; _timedTicks++; }
	}

	internal static void Report()
	{
		if (On)
		{
			long n = 0, m = 0, f = 0;
			for (int p = 0; p < Phases; p++) { n += _native[p]; m += _managed[p]; f += _failures[p]; }
			Console.WriteLine("[ITEM-CENSUS] entries native/managed/failures: " + n + "/" + m + "/" + f + " (owner managed " + _managed[Owner] + ", owner native " + _native[Owner] + "), declined: " + _declined);
			for (int p = 0; p < Phases; p++)
				Console.WriteLine("[ITEM-CENSUS] phase " + Names[p] + ": native=" + _native[p] + " managed=" + _managed[p] + " failures=" + _failures[p]);
		}
		if (Timing && _timedCalls > 0)
			Console.WriteLine("[ITEM-TIMING] live route: calls=" + _timedCalls + " ticks=" + _timedTicks + " total=" + _ms.ToString("F1") + " ms, per tick=" + (_ms / _timedTicks).ToString("F3") + " ms");
	}
}
