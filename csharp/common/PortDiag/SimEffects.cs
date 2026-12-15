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
	// Version 51 (plan 70 8d3d, decision 56): this tick's drained effects of the client kinds (the host's own list, the sweep's
	// reference). Cleared at each Play; the kinds are the ones in the sim's CLIENT_EFFECT_KINDS table: the coin state (24) and, plan 70
	// 8d5e (decision 69), the glow (25).
	internal const ushort ClientFxKind = 24, ClientGlowFxKind = 25;
	internal static readonly System.Collections.Generic.List<SimHost.NativeEffect> TickClientFx = new System.Collections.Generic.List<SimHost.NativeEffect>();

	/// Drops the effects queued so far without playing them: the oracle's fixtures (synthetic entities run by the projectile
	/// checks) queue effects that are not game play (plan 69, 7g6).
	internal static void DiscardPending()
	{
		while (Drain() > 0) { }
	}

	internal static void Play()
	{
		TickClientFx.Clear();
		// The stream is swapped in only when there is something to play, so a tick without effects touches nothing.
		int n = Drain();
		if (n == 0) return;
		using (Main.SwapRandom("Effects"))
		{
			while (n > 0)
			{
				for (int k = 0; k < n; k++)
				{
					if (_buf[k].Kind == ClientFxKind || _buf[k].Kind == ClientGlowFxKind) TickClientFx.Add(_buf[k]);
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
		// Plan 69, 7g6 s2: the lights a handler adds are logged under the entity the effect belongs to.
		int kind = 0, type = 0, slot = e.Entity;
		switch (e.Source)
		{
			case FxNpc: if (slot >= 0 && slot < Main.npc.Length && Main.npc[slot] != null) { kind = 1; type = Main.npc[slot].type; } break;
			case FxPlayer: if (slot >= 0 && slot < Main.player.Length) kind = 3; break;
			case FxItem: if (slot >= 0 && slot < Main.item.Length && Main.item[slot] != null) { kind = 4; type = Main.item[slot].type; } break;
			case FxProjectile: case FxProjectileKill: case FxProjectileScheduler: if (slot >= 0 && slot < Main.projectile.Length && Main.projectile[slot] != null) { kind = 2; type = Main.projectile[slot].type; } break;
		}
		LightRecorder.Push(kind, type, slot);
		try { return DispatchInner(ref e); }
		finally { LightRecorder.Pop(); }
	}

	private static bool DispatchInner(ref SimHost.NativeEffect e)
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
