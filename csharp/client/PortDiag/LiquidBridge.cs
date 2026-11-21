using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

public static class LiquidBridge
{
	public const int NeedRegion = 1;
	private const int OutputFull = 2;

	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeTile { public byte Liquid, LiquidType, Flags, Reserved; }
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeEntry { public int X, Y, Kill, Delay; }
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeState { public int UnderworldLayer; public byte QuickFall, QuickSettle, Reserved0, Reserved1; }
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct NativeCommand { public byte Kind, LiquidType, Reserved0, Reserved1; public int X, Y; }
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct SchedulerState { public int SkipCount, StuckCount, StuckAmount, Cycles, CurMaxLiquid, NumLiquid, NumBuffer, WetCounter, PanicCounter, PanicY; public byte Stuck, QuickFall, QuickSettle, PanicMode; }
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct SchedulerInput { public int ActivePlayers, MaxTilesY, NetMode; public byte GeneratingOrLoading, Reduced, Reserved0, Reserved1; }
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct SchedulerPlan { public int Start, End, KillLimit, PanicMinY, PanicMaxY, PanicRows; public byte FinishCycle, PanicOnly, PanicFinished, Reserved; }
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct AdmissionInput { public int X, Y, MaxTilesX, MaxTilesY, NumLiquid, CurMaxLiquid, NumBuffer; public byte Liquid, Checking, Blocked, Reserved; }
	[StructLayout(LayoutKind.Sequential, Pack = 1)] internal struct LiquidDelta { public int X, Y; public byte Liquid, LiquidType, Reserved0, Reserved1; }
	[StructLayout(LayoutKind.Sequential, Pack = 1)] internal struct PumpDelta { public int X, Y; public byte Liquid, LiquidType, Flags, Reserved; }

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_liquid_update_entry([In, Out] NativeTile[] tiles, int tileCount, int regionX, int regionY, int width, int height, ref NativeEntry entry, ref NativeState state, [Out] NativeCommand[] commands, int commandCapacity, out int commandCount);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_delete_entry([In, Out] NativeTile[] tiles, int tileCount, ref NativeEntry entry, int stuck, [Out] NativeCommand[] commands, int commandCapacity, out int commandCount, out int keep);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_scheduler_layout([Out] int[] sizes, int capacity);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_scheduler_reinit(ref SchedulerState state, int reduced);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_scheduler_start_panic(ref SchedulerState state, int maxTilesY);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_scheduler_begin_tick(ref SchedulerState state, ref SchedulerInput input, out SchedulerPlan plan);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_scheduler_admission(ref AdmissionInput input, out int action);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_scheduler_finish_cycle(ref SchedulerState state, out int clearAll);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_merge_types(int thisType, int water, int lava, int honey, int shimmer, out int tileType, out int liquidType);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_quick_settle_at(int originX,int originY,int maxTilesX,int maxTilesY,int generatingOrLoading,int generatingWorld,int remix,int lavaLine,int waterLine,double rockLayer,double oceanLevel,int beachDistance,int dungeonForceWater,int commit,[Out] LiquidDelta[] deltas,int deltaCapacity,out int deltaCount,out int finalX,out int finalY,out int originalKind);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_pump_entries([In, Out] NativeEntry[] entries,int entryCount,ref int cursor,int end,ref NativeState state,[Out] PumpDelta[] deltas,int deltaCapacity,out int deltaCount,[Out] NativeCommand[] commands,int commandCapacity,out int commandCount,out int processed);

	private static long _calls, _mismatches, _schedulerCalls, _schedulerMismatches, _deleteCalls, _deleteMismatches, _quickCalls, _quickMismatches, _pumpCalls, _pumpBatches;
	private static global::Terraria.Utilities.UnifiedRandom _demoRandom;
	private static bool _firstMismatchReported;
	private static bool _demoSchedulerHold;
	public static bool DemoSchedulerHeld => _demoSchedulerHold;
	public static void SetDemoSchedulerHold(bool value) { _demoSchedulerHold = value; }
	public static long Calls => _calls;
	public static long Mismatches => _mismatches;
	public static long SchedulerCalls => _schedulerCalls;
	public static long SchedulerMismatches => _schedulerMismatches;
	public static long DeleteCalls => _deleteCalls;
	public static long DeleteMismatches => _deleteMismatches;
	public static long QuickCalls => _quickCalls;
	public static long QuickMismatches => _quickMismatches;
	public static long PumpCalls => _pumpCalls;
	public static long PumpBatches => _pumpBatches;

	public sealed class Snapshot
	{
		internal NativeTile[] Tiles;
		internal NativeEntry Entry;
		internal NativeState State;
		internal int RegionX, RegionY;
		internal List<NativeCommand> ReferenceAdds;
	}
	private static Snapshot _recording;
	public static void BeginReference(Snapshot snapshot) { snapshot.ReferenceAdds = new List<NativeCommand>(); _recording = snapshot; }
	public static void RecordReferenceAddWater(int x, int y) { if (_recording != null) _recording.ReferenceAdds.Add(new NativeCommand { Kind = 1, X = x, Y = y }); }

	public static Snapshot Capture(global::Terraria.Liquid liquid)
	{
		var snapshot = new Snapshot {
			Tiles = new NativeTile[21], RegionX = liquid.x - 3, RegionY = liquid.y - 1,
			Entry = new NativeEntry { X = liquid.x, Y = liquid.y, Kill = liquid.kill, Delay = liquid.delay },
			State = new NativeState { UnderworldLayer = global::Terraria.Main.UnderworldLayer, QuickFall = global::Terraria.Liquid.quickFall ? (byte)1 : (byte)0, QuickSettle = global::Terraria.Liquid.quickSettle ? (byte)1 : (byte)0 }
		};
		for (int yy = 0; yy < 3; yy++) for (int xx = 0; xx < 7; xx++) snapshot.Tiles[yy * 7 + xx] = Pack(snapshot.RegionX + xx, snapshot.RegionY + yy);
		return snapshot;
	}

	public static bool TryLive(ref global::Terraria.Liquid liquid, Snapshot snapshot)
	{
		if (Environment.GetEnvironmentVariable("RUST_LIVE") != "1" || !Rust.Available()) return false;
		if (!Run(snapshot, out NativeTile[] tiles, out NativeEntry entry, out NativeCommand[] commands)) return false;
		ApplyTiles(snapshot, tiles);
		ApplyCommands(commands);
		liquid.x = entry.X; liquid.y = entry.Y; liquid.kill = entry.Kill; liquid.delay = entry.Delay;
		return true;
	}

	public static void Compare(global::Terraria.Liquid csharp, Snapshot snapshot)
	{
		_recording = null;
		if (!Rust.Available() || !Run(snapshot, out NativeTile[] tiles, out NativeEntry entry, out NativeCommand[] commands)) return;
		int referenceIndex = 0;
		foreach (var command in commands) if (command.Kind == 1) { if (snapshot.ReferenceAdds == null || referenceIndex >= snapshot.ReferenceAdds.Count || snapshot.ReferenceAdds[referenceIndex].X != command.X || snapshot.ReferenceAdds[referenceIndex].Y != command.Y) { Mismatch("command index=" + referenceIndex); return; } referenceIndex++; }
		if (snapshot.ReferenceAdds != null && referenceIndex != snapshot.ReferenceAdds.Count) { Mismatch("command count csharp=" + snapshot.ReferenceAdds.Count + " rust=" + referenceIndex); return; }
		for (int yy = 0; yy < 3; yy++) for (int xx = 0; xx < 7; xx++)
		{
			var actual = Pack(snapshot.RegionX + xx, snapshot.RegionY + yy);
			var rust = tiles[yy * 7 + xx];
			bool deferredRound = false;
			foreach (var command in commands)
				if (command.Kind == 3 && command.X == snapshot.RegionX + xx && command.Y == snapshot.RegionY + yy && rust.Liquid == 254 && actual.Liquid == 255) deferredRound = true;
			if (!deferredRound && (actual.Liquid != rust.Liquid || actual.LiquidType != rust.LiquidType || (actual.Flags & 24) != (rust.Flags & 24)))
			{ Mismatch("tile x=" + (snapshot.RegionX + xx) + " y=" + (snapshot.RegionY + yy) + " csharp=" + actual.Liquid + "/" + actual.LiquidType + " rust=" + rust.Liquid + "/" + rust.LiquidType + " entry=" + snapshot.Entry.X + "," + snapshot.Entry.Y + " kill/delay=" + snapshot.Entry.Kill + "/" + snapshot.Entry.Delay + " pre=" + Describe(snapshot.Tiles)); return; }
		}
		if (csharp.kill != entry.Kill || csharp.delay != entry.Delay) Mismatch("entry x=" + csharp.x + " y=" + csharp.y + " csharp kill/delay=" + csharp.kill + "/" + csharp.delay + " rust=" + entry.Kill + "/" + entry.Delay);
	}

	private static bool Run(Snapshot snapshot, out NativeTile[] tiles, out NativeEntry entry, out NativeCommand[] commands)
	{
		tiles = (NativeTile[])snapshot.Tiles.Clone(); entry = snapshot.Entry; NativeState state = snapshot.State; commands = new NativeCommand[64];
		int status = Call(tiles, 7, 3, snapshot.RegionX, snapshot.RegionY, ref entry, ref state, commands, out int count);
		if (status != 0) { Mismatch("native status=" + status + " at " + entry.X + "," + entry.Y); return false; }
		if (count != commands.Length) Array.Resize(ref commands, count);
		return true;
	}

	private static NativeTile Pack(int x, int y)
	{
		global::Terraria.Tile tile = global::Terraria.Main.tile[x, y];
		byte flags = 0;
		if (tile.nactive()) flags |= 1;
		if (global::Terraria.Main.tileSolid[tile.type]) flags |= 2;
		if (global::Terraria.Main.tileSolidTop[tile.type]) flags |= 4;
		if (tile.skipLiquid()) flags |= 8;
		if (tile.checkingLiquid()) flags |= 16;
		return new NativeTile { Liquid = tile.liquid, LiquidType = tile.liquidType(), Flags = flags };
	}

	private static void ApplyTiles(Snapshot snapshot, NativeTile[] tiles)
	{
		for (int yy=0;yy<3;yy++) for(int xx=0;xx<7;xx++) { var src=tiles[yy*7+xx]; var dst=global::Terraria.Main.tile[snapshot.RegionX+xx,snapshot.RegionY+yy]; dst.liquid=src.Liquid; dst.liquidType(src.LiquidType); dst.skipLiquid((src.Flags&8)!=0); dst.checkingLiquid((src.Flags&16)!=0); }
	}

	private static void ApplyCommands(NativeCommand[] commands)
	{
		foreach (var command in commands)
		{
			if (command.Kind == 1) { var tile = global::Terraria.Main.tile[command.X, command.Y]; bool finalSkip = tile.skipLiquid(); tile.checkingLiquid(false); global::Terraria.Liquid.AddWater(command.X, command.Y); tile.skipLiquid(finalSkip); }
			else if (command.Kind == 2) { if (command.LiquidType == 1) global::Terraria.Liquid.LavaCheck(command.X, command.Y); else if (command.LiquidType == 2) global::Terraria.Liquid.HoneyCheck(command.X, command.Y); else if (command.LiquidType == 3) global::Terraria.Liquid.ShimmerCheck(command.X, command.Y); }
			else if (command.Kind == 3 && NextRoundUp30() == 0) global::Terraria.Main.tile[command.X, command.Y].liquid = 255;
		}
	}

	public static int NextRoundUp30(){if(global::System.Environment.GetEnvironmentVariable("LIQUID_DEMO")=="1"){if(_demoRandom==null)_demoRandom=new global::Terraria.Utilities.UnifiedRandom(0x51A7E);return _demoRandom.Next(30);}return global::Terraria.WorldGen.genRand.Next(30);}
	public static void ResetDemoRandom(){_demoRandom=new global::Terraria.Utilities.UnifiedRandom(0x51A7E);}

	private static string Describe(NativeTile[] tiles)
	{
		string text = "";
		for (int i = 0; i < tiles.Length; i++) text += (i == 0 ? "" : ",") + tiles[i].Liquid + "/" + tiles[i].LiquidType + "/" + tiles[i].Flags;
		return text;
	}

	public sealed class SchedulerSnapshot
	{
		internal SchedulerState State;
		internal SchedulerPlan Plan;
		internal int Status;
	}

	private static SchedulerState CaptureSchedulerState(int wetCounter) => new SchedulerState {
		SkipCount = global::Terraria.Liquid.skipCount, StuckCount = global::Terraria.Liquid.stuckCount,
		StuckAmount = global::Terraria.Liquid.stuckAmount, Cycles = global::Terraria.Liquid.cycles,
		CurMaxLiquid = global::Terraria.Liquid.curMaxLiquid, NumLiquid = global::Terraria.Liquid.numLiquid,
		NumBuffer = global::Terraria.LiquidBuffer.numLiquidBuffer, WetCounter = wetCounter,
		PanicCounter = global::Terraria.Liquid.panicCounter, PanicY = global::Terraria.Liquid.panicY,
		Stuck = global::Terraria.Liquid.stuck ? (byte)1 : (byte)0, QuickFall = global::Terraria.Liquid.quickFall ? (byte)1 : (byte)0,
		QuickSettle = global::Terraria.Liquid.quickSettle ? (byte)1 : (byte)0, PanicMode = global::Terraria.Liquid.panicMode ? (byte)1 : (byte)0
	};

	private static SchedulerInput CaptureSchedulerInput()
	{
		int players = 0;
		for (int i = 0; i < 15; i++) if (global::Terraria.Main.player[i].active) players++;
		return new SchedulerInput { ActivePlayers = players, MaxTilesY = global::Terraria.Main.maxTilesY, NetMode = global::Terraria.Main.netMode,
			GeneratingOrLoading = global::Terraria.WorldGen.isGeneratingOrLoadingWorld ? (byte)1 : (byte)0,
			Reduced = global::Terraria.Main.Setting_UseReducedMaxLiquids ? (byte)1 : (byte)0 };
	}

	private static void ApplySchedulerState(SchedulerState state, ref int wetCounter)
	{
		global::Terraria.Liquid.skipCount = state.SkipCount; global::Terraria.Liquid.stuckCount = state.StuckCount;
		global::Terraria.Liquid.stuckAmount = state.StuckAmount; global::Terraria.Liquid.cycles = state.Cycles;
		global::Terraria.Liquid.curMaxLiquid = state.CurMaxLiquid; global::Terraria.Liquid.numLiquid = state.NumLiquid;
		global::Terraria.LiquidBuffer.numLiquidBuffer = state.NumBuffer; wetCounter = state.WetCounter;
		global::Terraria.Liquid.panicCounter = state.PanicCounter; global::Terraria.Liquid.panicY = state.PanicY;
		global::Terraria.Liquid.stuck = state.Stuck != 0; global::Terraria.Liquid.quickFall = state.QuickFall != 0;
		global::Terraria.Liquid.quickSettle = state.QuickSettle != 0; global::Terraria.Liquid.panicMode = state.PanicMode != 0;
	}

	private static int SchedulerBegin(ref SchedulerState state, out SchedulerPlan plan)
	{
		SchedulerInput input = CaptureSchedulerInput();
		_schedulerCalls++;
		return trs_liquid_scheduler_begin_tick(ref state, ref input, out plan);
	}

	public sealed class StateSnapshot { internal SchedulerState State; internal int Status; internal bool WasPanic; }
	public static StateSnapshot CaptureReInit()
	{
		if (!Rust.Available()) return null;
		SchedulerState state = default; _schedulerCalls++;
		int status = trs_liquid_scheduler_reinit(ref state, global::Terraria.Main.Setting_UseReducedMaxLiquids ? 1 : 0);
		return new StateSnapshot { State = state, Status = status };
	}
	public static bool TryLiveReInit(StateSnapshot snapshot, ref int wetCounter)
	{
		if (snapshot == null || snapshot.Status != 0 || Environment.GetEnvironmentVariable("RUST_LIVE") != "1") return false;
		ApplySchedulerState(snapshot.State, ref wetCounter); return true;
	}
	public static void CompareReInit(StateSnapshot snapshot, int wetCounter)
	{
		if (snapshot == null) return;
		SchedulerState actual = CaptureSchedulerState(wetCounter);
		if (snapshot.Status != 0 || !SchedulerStatesEqual(actual, snapshot.State)) { _schedulerMismatches++; Mismatch("ReInit state"); }
	}
	public static StateSnapshot CaptureStartPanic(int wetCounter)
	{
		if (!Rust.Available()) return null;
		SchedulerState state = CaptureSchedulerState(wetCounter); bool wasPanic = state.PanicMode != 0; _schedulerCalls++;
		int status = trs_liquid_scheduler_start_panic(ref state, global::Terraria.Main.maxTilesY);
		return new StateSnapshot { State = state, Status = status, WasPanic = wasPanic };
	}
	public static bool TryLiveStartPanic(StateSnapshot snapshot, ref int wetCounter)
	{
		if (snapshot == null || snapshot.Status != 0 || Environment.GetEnvironmentVariable("RUST_LIVE") != "1") return false;
		ApplySchedulerState(snapshot.State, ref wetCounter); return true;
	}
	public static void CompareStartPanic(StateSnapshot snapshot, int wetCounter)
	{
		if (snapshot == null) return;
		SchedulerState actual = CaptureSchedulerState(wetCounter);
		if (snapshot.Status != 0 || !SchedulerStatesEqual(actual, snapshot.State)) { _schedulerMismatches++; Mismatch("StartPanic state"); }
	}
	private static bool SchedulerStatesEqual(SchedulerState a, SchedulerState b) => a.SkipCount==b.SkipCount && a.StuckCount==b.StuckCount && a.StuckAmount==b.StuckAmount && a.Cycles==b.Cycles && a.CurMaxLiquid==b.CurMaxLiquid && a.NumLiquid==b.NumLiquid && a.NumBuffer==b.NumBuffer && a.WetCounter==b.WetCounter && a.PanicCounter==b.PanicCounter && a.PanicY==b.PanicY && a.Stuck==b.Stuck && a.QuickFall==b.QuickFall && a.QuickSettle==b.QuickSettle && a.PanicMode==b.PanicMode;

	public static SchedulerSnapshot CaptureScheduler(int wetCounter)
	{
		if (!Rust.Available()) return null;
		SchedulerState state = CaptureSchedulerState(wetCounter);
		int status = SchedulerBegin(ref state, out SchedulerPlan plan);
		return new SchedulerSnapshot { State = state, Plan = plan, Status = status };
	}

	public static void CompareScheduler(SchedulerSnapshot snapshot, int wetCounter)
	{
		if (snapshot == null) return;
		bool equal = snapshot.Status == 0
			&& global::Terraria.Liquid.cycles == snapshot.State.Cycles
			&& global::Terraria.Liquid.curMaxLiquid == snapshot.State.CurMaxLiquid
			&& global::Terraria.Liquid.quickFall == (snapshot.State.QuickFall != 0)
			&& wetCounter == snapshot.State.WetCounter
			&& global::Terraria.Liquid.panicCounter == snapshot.State.PanicCounter
			&& global::Terraria.Liquid.panicMode == (snapshot.State.PanicMode != 0)
			&& global::Terraria.Liquid.panicY == snapshot.State.PanicY;
		if (!equal) { _schedulerMismatches++; Mismatch("scheduler state csharp cycles/max/wet=" + global::Terraria.Liquid.cycles + "/" + global::Terraria.Liquid.curMaxLiquid + "/" + wetCounter + " rust=" + snapshot.State.Cycles + "/" + snapshot.State.CurMaxLiquid + "/" + snapshot.State.WetCounter); }
	}

	public static bool TryLiveUpdateLiquid(ref int wetCounter)
	{
		if (Environment.GetEnvironmentVariable("RUST_LIVE") != "1" || !Rust.Available()) return false;
		global::Terraria.Liquid.tilesIgnoreWater(true);
		SchedulerState state = CaptureSchedulerState(wetCounter);
		int status = SchedulerBegin(ref state, out SchedulerPlan plan);
		if (status != 0) { _schedulerMismatches++; Mismatch("scheduler begin status=" + status); global::Terraria.Liquid.tilesIgnoreWater(false); return false; }
		ApplySchedulerState(state, ref wetCounter);
		if (plan.PanicOnly != 0)
		{
			for (int y = plan.PanicMaxY; y >= plan.PanicMinY; y--) global::Terraria.Liquid.QuickWater(0, y, y);
			if (plan.PanicFinished != 0) global::Terraria.Liquid.LiquidBridgePanicFinished();
			global::Terraria.Liquid.tilesIgnoreWater(false);
			return true;
		}
		if (!PumpEntries(plan.Start, plan.End)) { global::Terraria.Liquid.tilesIgnoreWater(false); return false; }
		if (plan.FinishCycle != 0)
		{
			for (int i = global::Terraria.Liquid.numLiquid - 1; i >= 0; i--) if (global::Terraria.Main.liquid[i].kill >= plan.KillLimit) { var entry = global::Terraria.Main.liquid[i]; if (global::Terraria.Main.tile[entry.x, entry.y].liquid == 254) global::Terraria.Main.tile[entry.x, entry.y].liquid = 255; global::Terraria.Liquid.DelWater(i); }
			int promote = Math.Min(global::Terraria.Liquid.numLiquid, global::Terraria.LiquidBuffer.numLiquidBuffer);
			for (int i = 0; i < promote; i++) { var entry = global::Terraria.Main.liquidBuffer[0]; global::Terraria.Main.tile[entry.x, entry.y].checkingLiquid(false); global::Terraria.Liquid.AddWater(entry.x, entry.y); global::Terraria.LiquidBuffer.DelBuffer(0); }
			state = CaptureSchedulerState(wetCounter); _schedulerCalls++; status = trs_liquid_scheduler_finish_cycle(ref state, out int clearAll);
			if (status != 0) { _schedulerMismatches++; Mismatch("scheduler finish status=" + status); }
			else { ApplySchedulerState(state, ref wetCounter); if (clearAll != 0) { for (int i = global::Terraria.Liquid.numLiquid - 1; i >= 0; i--) global::Terraria.Liquid.DelWater(i); global::Terraria.Liquid.stuck = false; } }
		}
		global::Terraria.Liquid.LiquidBridgeFlushNetwork();
		global::Terraria.Liquid.tilesIgnoreWater(false);
		return true;
	}

	private static bool PumpEntries(int start, int end)
	{
		if (start >= end) return true;
		NativeEntry[] entries = new NativeEntry[end];
		for (int i = start; i < end; i++) { var source=global::Terraria.Main.liquid[i]; entries[i]=new NativeEntry{X=source.x,Y=source.y,Kill=source.kill,Delay=source.delay}; }
		NativeState state = new NativeState { UnderworldLayer=global::Terraria.Main.UnderworldLayer, QuickFall=global::Terraria.Liquid.quickFall?(byte)1:(byte)0, QuickSettle=global::Terraria.Liquid.quickSettle?(byte)1:(byte)0 };
		int cursor=start;
		while(cursor<end)
		{
			int before=cursor; PumpDelta[] deltas=new PumpDelta[512]; NativeCommand[] commands=new NativeCommand[32];
			int pumpEnd=end;
			int status=trs_liquid_pump_entries(entries,entries.Length,ref cursor,pumpEnd,ref state,deltas,deltas.Length,out int deltaCount,commands,commands.Length,out int commandCount,out int processed);
			if(status==OutputFull){deltas=new PumpDelta[deltaCount];commands=new NativeCommand[commandCount];cursor=before;status=trs_liquid_pump_entries(entries,entries.Length,ref cursor,pumpEnd,ref state,deltas,deltas.Length,out deltaCount,commands,commands.Length,out commandCount,out processed);}
			if(status!=0||processed<=0){_schedulerMismatches++;Mismatch("pump status="+status+" cursor="+before+" processed="+processed);return false;}
			global::Terraria.PortDiag.TileGridBridge.DrainNativeChanges();
			_pumpCalls++; if(processed>1)_pumpBatches++; _calls+=processed; Array.Resize(ref deltas,deltaCount); Array.Resize(ref commands,commandCount);
			foreach(var delta in deltas){var tile=global::Terraria.Main.tile[delta.X,delta.Y];tile.liquid=delta.Liquid;tile.liquidType(delta.LiquidType);tile.skipLiquid((delta.Flags&1)!=0);tile.checkingLiquid((delta.Flags&2)!=0);}
			for(int i=before;i<cursor;i++){global::Terraria.Main.liquid[i].x=entries[i].X;global::Terraria.Main.liquid[i].y=entries[i].Y;global::Terraria.Main.liquid[i].kill=entries[i].Kill;global::Terraria.Main.liquid[i].delay=entries[i].Delay;}
			ApplyCommands(commands);
		}
		return true;
	}

	/// Crosses the real C ABI with deterministic cases without touching Main.tile or the active queues.
	public static void SyntheticSweep()
	{
		if (!Rust.Available()) return;
		long callsBefore = _calls, mismatchesBefore = _mismatches;
		foreach (byte kind in new byte[] { 0, 1, 2, 3 })
		{
			var tiles = new NativeTile[7 * 3];
			tiles[3 + 7] = new NativeTile { Liquid = 200, LiquidType = kind };
			var entry = new NativeEntry { X = 10, Y = 20 };
			var state = new NativeState { UnderworldLayer = 100, QuickFall = 1 };
			var commands = new NativeCommand[32];
			int status = Call(tiles, 7, 3, 7, 19, ref entry, ref state, commands, out int count);
			if (status != 0 || tiles[3 + 14].Liquid != 200 || tiles[3 + 14].LiquidType != kind || count == 0)
				Mismatch("fall kind=" + kind + " status=" + status + " below=" + tiles[3 + 14].Liquid + " commands=" + count);
		}
		{
			var shortRegion = new NativeTile[5 * 3];
			shortRegion[2 + 5].Liquid = 100;
			var entry = new NativeEntry { X = 2, Y = 1 };
			var state = new NativeState();
			var commands = new NativeCommand[1];
			int status = Call(shortRegion, 5, 3, 0, 0, ref entry, ref state, commands, out _);
			if (status != NeedRegion || shortRegion[2 + 5].Liquid != 100) Mismatch("NEED_REGION status=" + status);
		}
		Console.WriteLine("[ORACLE] Liquid ABI sweep: " + (_calls - callsBefore) + " calls, " + (_mismatches - mismatchesBefore) + " mismatches");
		SchedulerSyntheticSweep();
	}

	private static void SchedulerSyntheticSweep()
	{
		long callsBefore = _schedulerCalls, mismatchesBefore = _schedulerMismatches;
		int[] sizes = new int[4];
		SchedulerCall(trs_liquid_scheduler_layout(sizes, sizes.Length), sizes[0] == 44 && sizes[1] == 16 && sizes[2] == 28 && sizes[3] == 32, "layout=" + string.Join(",", sizes));
		SchedulerState state = default;
		SchedulerCall(trs_liquid_scheduler_reinit(ref state, 0), state.Cycles == 10 && state.CurMaxLiquid == 25000, "reinit");
		state.NumLiquid = 10000;
		SchedulerInput input = new SchedulerInput { MaxTilesY = 2400 };
		int status = trs_liquid_scheduler_begin_tick(ref state, ref input, out SchedulerPlan plan);
		SchedulerCall(status, plan.Start == 0 && plan.End == 2500 && plan.KillLimit == 8, "begin=" + plan.Start + "/" + plan.End);
		AdmissionInput admission = new AdmissionInput { X = 10, Y = 10, MaxTilesX = 100, MaxTilesY = 100, CurMaxLiquid = 25000, Liquid = 1 };
		status = trs_liquid_scheduler_admission(ref admission, out int action);
		SchedulerCall(status, action == 1, "active=" + action);
		admission.NumLiquid = 24999;
		status = trs_liquid_scheduler_admission(ref admission, out action);
		SchedulerCall(status, action == 2, "buffer=" + action);
		status = trs_liquid_merge_types(2, 0, 1, 0, 0, out int mergeTile, out int mergeType);
		SchedulerCall(status, mergeTile == 230 && mergeType == 1, "merge=" + mergeTile + "/" + mergeType);
		state.NumLiquid = 100; state.StuckAmount = 100; state.StuckCount = 9999;
		status = trs_liquid_scheduler_finish_cycle(ref state, out int clearAll);
		SchedulerCall(status, clearAll == 1 && state.Stuck != 0, "stuck=" + clearAll);
		SchedulerCall(trs_liquid_scheduler_start_panic(ref state, 12), state.PanicMode != 0 && state.PanicY == 9, "panic");
		Console.WriteLine("[ORACLE] Liquid scheduler ABI sweep: " + (_schedulerCalls - callsBefore) + " calls, " + (_schedulerMismatches - mismatchesBefore) + " mismatches");
	}

	private static void SchedulerCall(int status, bool correct, string detail)
	{
		_schedulerCalls++;
		if (status == 0 && correct) return;
		_schedulerMismatches++;
		Mismatch("scheduler " + detail + " status=" + status);
	}

	public static void SelectMergeTypes(int thisType, bool water, bool lava, bool honey, bool shimmer, int csharpTile, int csharpType, out int tile, out int liquidType)
	{
		_schedulerCalls++;
		int status = trs_liquid_merge_types(thisType, water ? 1 : 0, lava ? 1 : 0, honey ? 1 : 0, shimmer ? 1 : 0, out int rustTile, out int rustType);
		if (status != 0 || rustTile != csharpTile || rustType != csharpType) { _schedulerMismatches++; Mismatch("merge this=" + thisType + " flags=" + water + "/" + lava + "/" + honey + "/" + shimmer + " csharp=" + csharpTile + "/" + csharpType + " rust=" + rustTile + "/" + rustType + " status=" + status); }
		bool live = Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0;
		tile = live ? rustTile : csharpTile; liquidType = live ? rustType : csharpType;
	}

	public sealed class AdmissionSnapshot { internal int X, Y, Action, Status, ActiveBefore, BufferBefore; internal bool CheckingBefore; }
	public static AdmissionSnapshot CaptureAdmission(int x, int y)
	{
		if (!Rust.Available() || global::Terraria.Main.tile[x, y] == null) return null;
		var tile = global::Terraria.Main.tile[x, y];
		AdmissionInput input = new AdmissionInput { X = x, Y = y, MaxTilesX = global::Terraria.Main.maxTilesX, MaxTilesY = global::Terraria.Main.maxTilesY,
			NumLiquid = global::Terraria.Liquid.numLiquid, CurMaxLiquid = global::Terraria.Liquid.curMaxLiquid, NumBuffer = global::Terraria.LiquidBuffer.numLiquidBuffer,
			Liquid = tile.liquid, Checking = tile.checkingLiquid() ? (byte)1 : (byte)0,
			Blocked = tile.nactive() && global::Terraria.Main.tileSolid[tile.type] && tile.type != 546 && !global::Terraria.Main.tileSolidTop[tile.type] ? (byte)1 : (byte)0 };
		_schedulerCalls++; int status = trs_liquid_scheduler_admission(ref input, out int action);
		return new AdmissionSnapshot { X = x, Y = y, Action = action, Status = status, ActiveBefore = input.NumLiquid, BufferBefore = input.NumBuffer, CheckingBefore = input.Checking != 0 };
	}
	public static bool AdmissionAllowsLive(AdmissionSnapshot snapshot) => snapshot == null || Environment.GetEnvironmentVariable("RUST_LIVE") != "1" || snapshot.Status != 0 || snapshot.Action != 0;
	public static void CompareAdmission(AdmissionSnapshot snapshot)
	{
		if (snapshot == null) return;
		bool checking = global::Terraria.Main.tile[snapshot.X, snapshot.Y].checkingLiquid();
		bool equal = snapshot.Status == 0 && (snapshot.Action == 0
			? global::Terraria.Liquid.numLiquid == snapshot.ActiveBefore && global::Terraria.LiquidBuffer.numLiquidBuffer == snapshot.BufferBefore && checking == snapshot.CheckingBefore
			: snapshot.Action == 1 ? global::Terraria.Liquid.numLiquid == snapshot.ActiveBefore + 1 && checking
			: global::Terraria.LiquidBuffer.numLiquidBuffer == snapshot.BufferBefore + 1 && checking);
		if (!equal) { _schedulerMismatches++; Mismatch("AddWater x=" + snapshot.X + " y=" + snapshot.Y + " action=" + snapshot.Action + " active=" + snapshot.ActiveBefore + "->" + global::Terraria.Liquid.numLiquid + " buffer=" + snapshot.BufferBefore + "->" + global::Terraria.LiquidBuffer.numLiquidBuffer); }
	}

	public sealed class DeleteSnapshot { internal int Index, ActiveBefore; internal NativeTile[] Tiles; internal NativeEntry Entry; }
	public static DeleteSnapshot CaptureDelete(int index)
	{
		if (!Rust.Available()) return null;
		var e = global::Terraria.Main.liquid[index]; int x = e.x, y = e.y;
		return new DeleteSnapshot { Index = index, ActiveBefore = global::Terraria.Liquid.numLiquid,
			Entry = new NativeEntry { X = x, Y = y, Kill = e.kill, Delay = e.delay },
			Tiles = new[] { Pack(x - 1, y), Pack(x + 1, y), Pack(x, y + 1), Pack(x, y), Pack(x, y - 1) } };
	}
	private static int RunDelete(DeleteSnapshot snapshot, out NativeTile[] tiles, out NativeEntry entry, out NativeCommand[] commands, out bool keep)
	{
		tiles = (NativeTile[])snapshot.Tiles.Clone(); entry = snapshot.Entry; commands = new NativeCommand[8]; _deleteCalls++;
		int status = trs_liquid_delete_entry(tiles, tiles.Length, ref entry, global::Terraria.Liquid.stuck ? 1 : 0, commands, commands.Length, out int count, out int rawKeep);
		if (status == OutputFull) { commands = new NativeCommand[count]; status = trs_liquid_delete_entry(tiles, tiles.Length, ref entry, global::Terraria.Liquid.stuck ? 1 : 0, commands, commands.Length, out count, out rawKeep); }
		if (count != commands.Length) Array.Resize(ref commands, count); keep = rawKeep != 0; return status;
	}
	private static void ApplyDeleteTiles(DeleteSnapshot snapshot, NativeTile[] tiles)
	{
		int x = snapshot.Entry.X, y = snapshot.Entry.Y; int[] xs = { x - 1, x + 1, x, x, x }; int[] ys = { y, y, y + 1, y, y - 1 };
		for (int i = 0; i < 5; i++) { var tile = global::Terraria.Main.tile[xs[i], ys[i]]; tile.liquid = tiles[i].Liquid; tile.liquidType(tiles[i].LiquidType); }
	}
	public static bool TryLiveDelete(int index, DeleteSnapshot snapshot)
	{
		if (snapshot == null || Environment.GetEnvironmentVariable("RUST_LIVE") != "1") return false;
		int status = RunDelete(snapshot, out NativeTile[] tiles, out NativeEntry entry, out NativeCommand[] commands, out bool keep);
		if (status != 0) { _deleteMismatches++; Mismatch("DelWater native status=" + status); return false; }
		ApplyDeleteTiles(snapshot, tiles);
		foreach (var command in commands) if (command.Kind == 1) global::Terraria.Liquid.AddWater(command.X, command.Y);
		if (keep) { global::Terraria.Main.liquid[index].kill = entry.Kill; return true; }
		int x = entry.X, y = entry.Y; var center = global::Terraria.Main.tile[x, y];
		foreach (var command in commands) if (command.Kind == 2) { if (command.LiquidType == 1) global::Terraria.Liquid.LiquidBridgeLavaDeleteEffects(x, y); else if (command.LiquidType == 2) global::Terraria.Liquid.HoneyCheck(x, y); else if (command.LiquidType == 3) global::Terraria.Liquid.ShimmerCheck(x, y); }
		if (global::Terraria.Main.netMode == 2) global::Terraria.Liquid.NetSendLiquid(x, y);
		global::Terraria.Liquid.numLiquid--; center.checkingLiquid(false); var last = global::Terraria.Main.liquid[global::Terraria.Liquid.numLiquid]; global::Terraria.Main.liquid[index].x = last.x; global::Terraria.Main.liquid[index].y = last.y; global::Terraria.Main.liquid[index].kill = last.kill;
		global::Terraria.Liquid.LiquidBridgePlantDeleteEffects(x, y);
		return true;
	}
	public static void CompareDelete(DeleteSnapshot snapshot)
	{
		if (snapshot == null) return;
		int status = RunDelete(snapshot, out NativeTile[] tiles, out NativeEntry entry, out NativeCommand[] commands, out bool keep);
		bool countEqual = global::Terraria.Liquid.numLiquid == snapshot.ActiveBefore - (keep ? 0 : 1);
		bool hasInteraction = Array.Exists(commands, c => c.Kind == 2);
		var center = global::Terraria.Main.tile[snapshot.Entry.X, snapshot.Entry.Y];
		bool tileEqual = hasInteraction || (center.liquid == tiles[3].Liquid && center.liquidType() == tiles[3].LiquidType);
		if (status != 0 || !countEqual || !tileEqual) { _deleteMismatches++; Mismatch("DelWater index=" + snapshot.Index + " keep=" + keep + " count=" + snapshot.ActiveBefore + "->" + global::Terraria.Liquid.numLiquid + " status=" + status); }
	}

	public sealed class QuickSnapshot { internal int OriginX, OriginY, FinalX, FinalY, OriginalKind, Status; internal bool Committed; internal LiquidDelta[] Deltas; }
	public static QuickSnapshot CaptureQuickSettle(int x, int y)
	{
		if (!Rust.Available() || !TileGridBridge.On) return null;
		SolidCollisionBridge.EnsureRules(); bool live = Environment.GetEnvironmentVariable("RUST_LIVE") == "1";
		LiquidDelta[] deltas = new LiquidDelta[256]; bool generating = global::Terraria.WorldGen.generatingWorld;
		int status = CallQuick(x, y, 0, live && !generating, ref deltas, out int count, out int finalX, out int finalY, out int originalKind);
		if (status == 0 && generating)
		{
			ushort originWall = global::Terraria.Main.tile[x, y].wall;
			bool forceWater = global::Terraria.GameContent.Generation.Dungeon.DungeonUtils.InAnyPotentialDungeonBounds(finalX, finalY) && global::Terraria.GameContent.Generation.Dungeon.DungeonUtils.IsConsideredDungeonWall(originWall, true);
			if (live || forceWater) status = CallQuick(x, y, forceWater ? 1 : 0, live, ref deltas, out count, out finalX, out finalY, out originalKind);
		}
		if (count != deltas.Length) Array.Resize(ref deltas, count);
		return new QuickSnapshot { OriginX=x, OriginY=y, FinalX=finalX, FinalY=finalY, OriginalKind=originalKind, Status=status, Committed=live&&status==0, Deltas=deltas };
	}
	private static int CallQuick(int x, int y, int dungeonForceWater, bool commit, ref LiquidDelta[] deltas, out int count, out int finalX, out int finalY, out int originalKind)
	{
		_quickCalls++;
		int status = trs_liquid_quick_settle_at(x,y,global::Terraria.Main.maxTilesX,global::Terraria.Main.maxTilesY,global::Terraria.WorldGen.isGeneratingOrLoadingWorld?1:0,global::Terraria.WorldGen.generatingWorld?1:0,global::Terraria.WorldGen.remixWorldGen?1:0,global::Terraria.WorldBuilding.GenVars.lavaLine,global::Terraria.WorldBuilding.GenVars.waterLine,global::Terraria.Main.rockLayer,global::Terraria.WorldGen.oceanLevel,global::Terraria.WorldGen.beachDistance,dungeonForceWater,commit?1:0,deltas,deltas.Length,out count,out finalX,out finalY,out originalKind);
		if (status == OutputFull) { deltas = new LiquidDelta[count]; _quickCalls++; status = trs_liquid_quick_settle_at(x,y,global::Terraria.Main.maxTilesX,global::Terraria.Main.maxTilesY,global::Terraria.WorldGen.isGeneratingOrLoadingWorld?1:0,global::Terraria.WorldGen.generatingWorld?1:0,global::Terraria.WorldGen.remixWorldGen?1:0,global::Terraria.WorldBuilding.GenVars.lavaLine,global::Terraria.WorldBuilding.GenVars.waterLine,global::Terraria.Main.rockLayer,global::Terraria.WorldGen.oceanLevel,global::Terraria.WorldGen.beachDistance,dungeonForceWater,commit?1:0,deltas,deltas.Length,out count,out finalX,out finalY,out originalKind); }
		if (status == 0 && commit) global::Terraria.PortDiag.TileGridBridge.DrainNativeChanges();
		return status;
	}
	public static bool TryLiveQuickSettle(QuickSnapshot snapshot)
	{
		if (snapshot == null || !snapshot.Committed) return false;
		foreach (var delta in snapshot.Deltas) { var tile=global::Terraria.Main.tile[delta.X,delta.Y]; tile.liquid=delta.Liquid; tile.liquidType(delta.LiquidType); }
		if (global::Terraria.Main.tile[snapshot.FinalX,snapshot.FinalY].liquid > 0) global::Terraria.Liquid.LiquidBridgeQuickInteractions(snapshot.FinalX,snapshot.FinalY,snapshot.OriginalKind);
		return true;
	}
	public static void CompareQuickSettle(QuickSnapshot snapshot)
	{
		if (snapshot == null) return; bool equal=snapshot.Status==0;
		foreach (var delta in snapshot.Deltas) { var tile=global::Terraria.Main.tile[delta.X,delta.Y]; if (tile.liquid!=delta.Liquid || tile.liquidType()!=delta.LiquidType) { if (delta.X==snapshot.FinalX&&delta.Y==snapshot.FinalY&&snapshot.OriginalKind!=0) continue; equal=false; break; } }
		if (!equal) { _quickMismatches++; Mismatch("QuickWater origin="+snapshot.OriginX+","+snapshot.OriginY+" final="+snapshot.FinalX+","+snapshot.FinalY+" status="+snapshot.Status); }
	}

	private static int Call(NativeTile[] tiles, int width, int height, int x, int y, ref NativeEntry entry, ref NativeState state, NativeCommand[] commands, out int count)
	{
		_calls++;
		int status = trs_liquid_update_entry(tiles, tiles.Length, x, y, width, height, ref entry, ref state, commands, commands.Length, out count);
		if (status == OutputFull)
		{
			commands = new NativeCommand[count];
			status = trs_liquid_update_entry(tiles, tiles.Length, x, y, width, height, ref entry, ref state, commands, commands.Length, out count);
		}
		return status;
	}

	private static void Mismatch(string detail)
	{
		_mismatches++;
		Rust.RecordBridgeCall(true, _firstMismatchReported ? null : "MISMATCH Liquid " + detail);
		_firstMismatchReported = true;
	}

	internal static string Summary() => "[RUST] liquid: " + _calls + " calls, " + _mismatches + " mismatches; pump: " + _pumpCalls + " crossings, " + _pumpBatches + " multi-entry; scheduler: " + _schedulerCalls + " calls, " + _schedulerMismatches + " mismatches; delete: " + _deleteCalls + " calls, " + _deleteMismatches + " mismatches; quick: " + _quickCalls + " calls, " + _quickMismatches + " mismatches";
}
