using System;
using System.Collections.Generic;

namespace Terraria.PortDiag;

// Platform step 1c (plans/63): SIM_SNAPSHOT_SWEEP=1 reads every published snapshot back from the native interface and
// compares each row with the managed object it describes, field by field, and the row count with the active entities.
// Read-only. Report at exit: `[SIM] snapshot sweep: ...`.
internal static unsafe class SimSnapshotSweep
{
	private static int _state;
	private static SimHost.NativeEntitySnap[] _buf = new SimHost.NativeEntitySnap[2048];
	private static long _ticks, _rows, _mismatches;
	private static readonly List<string> _first = new List<string>();

	internal static bool On
	{
		get
		{
			if (_state == 0) _state = Environment.GetEnvironmentVariable("SIM_SNAPSHOT_SWEEP") == "1" ? 1 : -1;
			return _state == 1;
		}
	}

	internal static void Check()
	{
		SimHost.NativeWorldSnap world;
		int count;
		int status;
		fixed (SimHost.NativeEntitySnap* p = _buf) status = SimHost.trs_sim_snapshot_read(&world, p, _buf.Length, out count);
		if (status == 2)
		{
			_buf = new SimHost.NativeEntitySnap[count * 2];
			fixed (SimHost.NativeEntitySnap* p = _buf) status = SimHost.trs_sim_snapshot_read(&world, p, _buf.Length, out count);
		}
		_ticks++;
		if (status != 0) { Miss("read status " + status); return; }
		if (world.Tick != SimHost.Tick || world.Time != Main.time || (world.DayTime != 0) != Main.dayTime || world.MoonPhase != Main.moonPhase) Miss("world at tick " + SimHost.Tick);
		int expected = 0;
		for (int i = 0; i < 255; i++) if (Main.player[i].active) expected++;
		for (int i = 0; i < Main.maxNPCs; i++) if (Main.npc[i].active) expected++;
		for (int i = 0; i < Main.maxProjectiles; i++) if (Main.projectile[i].active) expected++;
		for (int i = 0; i < 400; i++) if (Main.item[i].active) expected++;
		if (count != expected) Miss("rows " + count + " active " + expected + " at tick " + SimHost.Tick);
		for (int k = 0; k < count; k++)
		{
			_rows++;
			SimHost.NativeEntitySnap got = _buf[k];
			SimHost.NativeEntitySnap want = got.Kind switch
			{
				SimHost.SnapPlayer => SimHost.PlayerRow(got.Index),
				SimHost.SnapNpc => SimHost.NpcRow(got.Index),
				SimHost.SnapProjectile => SimHost.ProjectileRow(got.Index),
				_ => SimHost.ItemRow(got.Index),
			};
			if (!Same(got, want)) Miss("kind " + got.Kind + " slot " + got.Index + " at tick " + SimHost.Tick);
		}
	}

	private static bool Same(SimHost.NativeEntitySnap a, SimHost.NativeEntitySnap b)
	{
		byte* pa = (byte*)&a, pb = (byte*)&b;
		for (int i = 0; i < sizeof(SimHost.NativeEntitySnap); i++) if (pa[i] != pb[i]) return false;
		return true;
	}

	private static void Miss(string what)
	{
		_mismatches++;
		if (_first.Count < 8) _first.Add(what);
	}

	internal static void Report()
	{
		if (!On) return;
		Console.WriteLine("[SIM] snapshot sweep: ticks " + _ticks + ", rows " + _rows + ", mismatches " + _mismatches + (_first.Count == 0 ? "" : "; first: " + string.Join(" | ", _first)));
	}
}
