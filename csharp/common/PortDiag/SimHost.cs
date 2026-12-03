using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Platform step 1 (plans/63, PLATFORM_ARCHITECTURE §3): the host side of the simulation interface
// (rust/crates/terraria_rs/src/sim). Main.DoUpdateInWorld_Inner calls BeginTick before its phases and EndTick after them
// (rewriter mode `sim-tick`). With SIM_INTERFACE=1 the tick's inputs are recorded (SimInput), the snapshot is packed and
// published, and the effect queue is played; SIM_SNAPSHOT_SWEEP=1 also reads every snapshot back and compares it with
// the managed objects (SimSnapshotSweep). Without the flag both calls return at once.
internal static unsafe class SimHost
{
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativePlayerInput
	{
		public uint Tick;
		public int Player;
		public byte Source;
		public uint Controls;
		public uint Requests;
		public sbyte Direction;
		public byte PulleyDir;
		public float GravDir;
		public int SelectedItem;
		public float MouseWorldX, MouseWorldY;
	}

	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativePlayerSync
	{
		public uint Tick;
		public int Player;
		public float PositionX, PositionY, VelocityX, VelocityY;
		public int Mount;
		public byte Ghost, VortexStealthActive;
	}

	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeEffect
	{
		public uint Tick;
		public byte Source;
		public int Entity;
		public ushort Kind;
		public fixed int Ints[8];
		public fixed float Floats[16];
	}

	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeEntitySnap
	{
		public byte Kind;
		public int Index, Type;
		public float PrevX, PrevY, X, Y, VelocityX, VelocityY;
		public int Width, Height;
		public sbyte Direction, SpriteDirection;
		public float Rotation;
		public int Frame;
		public fixed float Ai[4];
		public int Alpha;
		public float Scale;
		public int Life;
	}

	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeWorldSnap
	{
		public uint Tick;
		public double Time;
		public byte DayTime;
		public int MoonPhase;
		public float WindSpeed;
		public byte Raining;
	}

	internal const byte SnapPlayer = 0, SnapNpc = 1, SnapProjectile = 2, SnapItem = 3;

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_layout(out int input, out int sync, out int effect, out int entity, out int world);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_begin_tick(uint tick);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_end_tick();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_set_defer_effects(int on);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_tick_next();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_phase_count();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_phase_name(int k, out IntPtr ptr, out int len);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_record_input(NativePlayerInput* input);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_record_sync(NativePlayerSync* sync);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_input_counts(out int inputs, out int syncs);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_drain_effects(NativeEffect* output, int capacity, out int count);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_push_effect(NativeEffect* effect);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_world(NativeWorldSnap* world);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_push(NativeEntitySnap* rows, int count);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_snapshot_publish();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_snapshot_read(NativeWorldSnap* world, NativeEntitySnap* rows, int capacity, out int count);

	// Step 1d part 8: true when the pumps and the host queue presentation as effects (SIM_EFFECTS=1, set in On).
	internal static bool EffectsDeferred;
	private static int _state; // 0 unknown, 1 on, -1 off
	private static uint _tick;
	private static NativeEntitySnap[] _rows = new NativeEntitySnap[2048];
	internal static long Ticks, Entities, Inputs, Syncs;

	internal static bool On
	{
		get
		{
			if (_state == 0)
			{
				bool effects = Environment.GetEnvironmentVariable("SIM_EFFECTS") == "1";
				_state = Environment.GetEnvironmentVariable("SIM_INTERFACE") == "1" || effects || Environment.GetEnvironmentVariable("SIM_LIVE") == "1" || Environment.GetEnvironmentVariable("SIM_SNAPSHOT_SWEEP") == "1" ? (LayoutOk() ? 1 : -1) : -1;
				// Step 1d: the pumps queue presentation as effects, played in EndTick (SimEffects).
				if (_state == 1 && effects) { trs_sim_set_defer_effects(1); EffectsDeferred = true; Console.WriteLine("[SIM] effects deferred"); }
			}
			return _state == 1;
		}
	}

	// Queue an effect from the host (a managed emitter); the effects play after the tick, as the native ones.
	internal static void PushEffect(NativeEffect* effect)
	{
		trs_sim_push_effect(effect);
	}

	internal static uint Tick => _tick;

	private static bool LayoutOk()
	{
		int input, sync, effect, entity, world;
		try
		{
			if (trs_sim_layout(out input, out sync, out effect, out entity, out world) != 0) { Console.WriteLine("[SIM] layout call failed; interface off"); return false; }
		}
		catch (Exception e) when (e is DllNotFoundException || e is EntryPointNotFoundException)
		{
			Console.WriteLine("[SIM] no native interface (" + e.GetType().Name + "); interface off");
			return false;
		}
		bool ok = input == sizeof(NativePlayerInput) && sync == sizeof(NativePlayerSync) && effect == sizeof(NativeEffect) && entity == sizeof(NativeEntitySnap) && world == sizeof(NativeWorldSnap);
		Console.WriteLine("[SIM] layout " + (ok ? "ok" : "MISMATCH") + ": input=" + input + "/" + sizeof(NativePlayerInput) + " sync=" + sync + "/" + sizeof(NativePlayerSync) + " effect=" + effect + "/" + sizeof(NativeEffect) + " entity=" + entity + "/" + sizeof(NativeEntitySnap) + " world=" + world + "/" + sizeof(NativeWorldSnap));
		return ok;
	}

	private static int _phasesState; // 0 unknown, 1 native order, -1 the host's own
	internal static long PhasesRun;

	// Step 1e: the tick's phases in the order the native side hands them out (Main.__SimPhase, rewriter mode
	// sim-phases). SIM_LIVE=1 turns it on (and the interface with it); the phase names must match the native list, else
	// the host keeps its own order. Returns false when the caller should run its own statements.
	internal static bool RunPhases(Main main)
	{
		if (_phasesState == 0) _phasesState = Environment.GetEnvironmentVariable("SIM_LIVE") == "1" && On && PhaseNamesMatch() ? 1 : -1;
		if (_phasesState != 1) return false;
		for (int k = trs_sim_tick_next(); k >= 0; k = trs_sim_tick_next())
		{
			main.__SimPhase(k);
			PhasesRun++;
		}
		return true;
	}

	private static bool PhaseNamesMatch()
	{
		string[] host = Main.__SimPhaseNames;
		int n = trs_sim_phase_count();
		bool ok = n == host.Length;
		for (int k = 0; ok && k < n; k++)
		{
			ok = trs_sim_phase_name(k, out IntPtr ptr, out int len) == 0 && Marshal.PtrToStringUTF8(ptr, len) == host[k];
		}
		Console.WriteLine("[SIM] tick order " + (ok ? "native (" + n + " phases)" : "MISMATCH (native " + n + ", host " + host.Length + "); host order kept"));
		return ok;
	}

	// Before the tick's phases.
	internal static void BeginTick()
	{
		if (!On) return;
		_tick = Main.GameUpdateCount;
		trs_sim_begin_tick(_tick);
	}

	// After the tick's phases: count the inputs, publish the snapshot, play the effects.
	internal static void EndTick()
	{
		if (!On) return;
		trs_sim_end_tick();
		Ticks++;
		if (trs_sim_input_counts(out int inputs, out int syncs) == 0) { Inputs += inputs; Syncs += syncs; }
		PublishSnapshot();
		SimEffects.Play();
		if (SimSnapshotSweep.On) SimSnapshotSweep.Check();
	}

	private static void PublishSnapshot()
	{
		var world = new NativeWorldSnap
		{
			Time = Main.time,
			DayTime = (byte)(Main.dayTime ? 1 : 0),
			MoonPhase = Main.moonPhase,
			WindSpeed = Main.windSpeedCurrent,
			Raining = (byte)(Main.raining ? 1 : 0),
		};
		trs_sim_snapshot_world(&world);
		int n = 0;
		for (int i = 0; i < 255; i++) if (Main.player[i].active) Add(ref n, PlayerRow(i));
		for (int i = 0; i < Main.maxNPCs; i++) if (Main.npc[i].active) Add(ref n, NpcRow(i));
		for (int i = 0; i < Main.maxProjectiles; i++) if (Main.projectile[i].active) Add(ref n, ProjectileRow(i));
		for (int i = 0; i < 400; i++) if (Main.item[i].active) Add(ref n, ItemRow(i));
		fixed (NativeEntitySnap* p = _rows) trs_sim_snapshot_push(p, n);
		trs_sim_snapshot_publish();
		Entities += n;
	}

	private static void Add(ref int n, NativeEntitySnap row)
	{
		if (n == _rows.Length) Array.Resize(ref _rows, _rows.Length * 2);
		_rows[n++] = row;
	}

	private static NativeEntitySnap Base(byte kind, Entity e, int type)
	{
		return new NativeEntitySnap
		{
			Kind = kind, Index = e.whoAmI, Type = type,
			PrevX = e.oldPosition.X, PrevY = e.oldPosition.Y, X = e.position.X, Y = e.position.Y,
			VelocityX = e.velocity.X, VelocityY = e.velocity.Y, Width = e.width, Height = e.height,
			Direction = (sbyte)e.direction,
		};
	}

	internal static NativeEntitySnap PlayerRow(int i)
	{
		Player p = Main.player[i];
		var r = Base(SnapPlayer, p, 0);
		r.SpriteDirection = (sbyte)p.direction;
		r.Rotation = p.fullRotation;
		r.Frame = p.bodyFrame.Y;
		r.Scale = 1f;
		r.Life = p.statLife;
		return r;
	}

	internal static NativeEntitySnap NpcRow(int i)
	{
		NPC n = Main.npc[i];
		var r = Base(SnapNpc, n, n.netID);
		r.SpriteDirection = (sbyte)n.spriteDirection;
		r.Rotation = n.rotation;
		r.Frame = n.frame.Y;
		for (int k = 0; k < 4; k++) r.Ai[k] = n.ai[k];
		r.Alpha = n.alpha;
		r.Scale = n.scale;
		r.Life = n.life;
		return r;
	}

	internal static NativeEntitySnap ProjectileRow(int i)
	{
		Projectile j = Main.projectile[i];
		var r = Base(SnapProjectile, j, j.type);
		r.SpriteDirection = (sbyte)j.spriteDirection;
		r.Rotation = j.rotation;
		r.Frame = j.frame;
		for (int k = 0; k < 3; k++) r.Ai[k] = j.ai[k];
		r.Alpha = j.alpha;
		r.Scale = j.scale;
		r.Life = j.timeLeft;
		return r;
	}

	internal static NativeEntitySnap ItemRow(int i)
	{
		WorldItem it = Main.item[i];
		var r = Base(SnapItem, it, it.type);
		r.Scale = 1f;
		r.Life = it.stack;
		return r;
	}

	internal static string Summary()
	{
		return "[SIM] ticks=" + Ticks + " entities=" + Entities + " inputs=" + Inputs + " syncs=" + Syncs + " effects=" + SimEffects.Played + " unhandled=" + SimEffects.Unhandled + " phases=" + PhasesRun;
	}
}
