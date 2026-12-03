using System;

namespace Terraria.PortDiag;

// Platform step 1d (plans/63): plays the simulation's effect queue after the tick. Each effect carries the command a
// pump used to yield for it; Play hands it to the handler that answered that command before, under its own random
// stream (Main.SwapRandom("Effects")), so presentation no longer draws from the simulation's streams (decision of
// 2026-12-03).
internal static unsafe class SimEffects
{
	internal const byte FxPlayer = 0, FxNpc = 1, FxProjectile = 2, FxItem = 3, FxWorld = 4, FxProjectileKill = 5, FxProjectileScheduler = 6;
	private static readonly SimHost.NativeEffect[] _buf = new SimHost.NativeEffect[256];
	internal static long Played, Unhandled;

	internal static void Play()
	{
		// The stream is swapped in only when there is something to play, so a tick without effects touches nothing.
		int n = Drain();
		if (n == 0) return;
		using (Main.SwapRandom("Effects"))
		{
			while (n > 0)
			{
				for (int k = 0; k < n; k++)
				{
					Played++;
					bool ok;
					// A handler's failure is counted and logged, never thrown into the tick.
					try { ok = Dispatch(ref _buf[k]); }
					catch (Exception x) { ok = false; if (Unhandled < 8) Console.Error.WriteLine("[SIM] effect source " + _buf[k].Source + " kind " + _buf[k].Kind + " failed: " + x.Message); }
					if (!ok) Unhandled++;
				}
				n = Drain();
			}
		}
	}

	private static int Drain()
	{
		fixed (SimHost.NativeEffect* p = _buf)
		{
			return SimHost.trs_sim_drain_effects(p, _buf.Length, out int n) == 0 ? n : 0;
		}
	}

	// The handler of each source (the module whose pump queued the effect).
	private static bool Dispatch(ref SimHost.NativeEffect e)
	{
		switch (e.Source)
		{
			case FxNpc: return NpcBridge.PlayEffect(e.Entity, ref e);
			case FxPlayer: return PlayerBridge.PlayEffect(e.Entity, ref e);
			case FxItem: return ItemCalls.PlayEffect(e.Entity, ref e);
			case FxProjectile: return ProjectileBridge.PlayEffect(e.Entity, ref e);
			case FxProjectileKill: return ProjectileBridge.PlayKillEffect(e.Entity, ref e);
			case FxProjectileScheduler: return ProjectileBridge.PlaySchedulerEffect(e.Entity, ref e);
			default: return false;
		}
	}
}
