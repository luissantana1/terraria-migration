using System;
using System.Reflection;
using System.Runtime.InteropServices;
using Terraria;

namespace Terraria.PortDiag;

// ABI 35 phase D4: the one-call player update (plan 58 "D4"; the plan-54 walk). The native walk trs_player_update_all
// (rust/crates/terraria_rs/src/player/update_all.rs) owns the slot order and the inactive skip; this driver executes its
// commands with the per-player bridge's own helpers: SNAPSHOT packs the slot (as RunNative does before an entry), the
// entry's commands run as RunPumpAt runs them, COMMIT applies the finished slot and counts it (pristine UpdateWorld_Players'
// `num` / `num2`), and a failed slot is restored and runs the managed Update body (pristine's try/catch around Update).
// Enabled by PLAYER_UPDATE_ALL=1 (with PLAYER_LIVE=1); the default is the per-player loop, unchanged.
internal static unsafe partial class PlayerBridge
{
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_player_update_all_layout(int* size);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_player_update_all(byte* walk, NativePlayerHostResult* result, byte* active, NativePlayerWorldInput* input, NativeNpcPlayer* players, int playerCount, NativeNpcPeer* npcs, int npcCount, NativePlayerProjectilePeer* projectiles, int projectileCount, NativeNpcCommand* command);

	/// The walk's commands (rust update_all.rs: 490..492).
	private const int WalkSnapshot = 490, WalkCommit = 491, WalkDone = 492;
	/// The entry state inside the walk memory (rust `WALK_STATE_OFFSET`).
	private const int WalkStateOffset = 12;

	private static readonly bool _updateAllOn = PortDiagEnv.Get("PLAYER_UPDATE_ALL") == "1";
	private static readonly IntPtr[] _walkMemory = new IntPtr[4];
	private static int _walkSize;
	private static bool WalkCanaryOk(int depth)
	{
		byte* p = (byte*)_walkMemory[depth] + _walkSize;
		for (int k = 0; k < 256; k++) if (p[k] != 0xAB) return false;
		return true;
	}
	private static readonly MethodInfo _updateManagedBody = typeof(Player).GetMethod("UpdateCSharp", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static NativePlayerRecord _walkBefore;
	private static NativePlayerStatics _walkBeforeStatics;
	private static NativeNpcRng _walkBeforeRng;

	/// The hook of Main.UpdateWorld_Players (rewriter mode player-update-all): true when the walk ran the whole slot loop;
	/// num and num2 are then the active and the sleeping counts of the pristine loop.
	internal static bool UpdateAll(ref int num, ref int num2)
	{
		if (!_updateAllOn || !PortDiagEnv.PlayerLive || _updateOff || !Ready() || !Routed(PlayerEntry.Update)) return false;
		// The walk's layout is checked once, before any walk work: a mismatch turns the walk off (logged once) and the
		// per-player bridge runs, so the tick never throws from here.
		if (_walkLayout == 0) _walkLayout = CheckWalkLayout() ? 1 : -1;
		if (_walkLayout != 1) return false;
		int depth = _depth++;
		try { RunUpdateAll(depth, ref num, ref num2); }
		finally { _depth--; }
		return true;
	}

	/// 0 not checked, 1 the walk is usable, -1 the walk is off (the layout check failed).
	private static int _walkLayout;

	private static bool CheckWalkLayout()
	{
		try
		{
			int size = 0;
			int status = trs_player_update_all_layout(&size);
			if (status != 0 || size < WalkStateOffset + sizeof(NativePlayerState))
			{
				Console.WriteLine("[PLAYER] update-all: walk layout check failed (status " + status + ", size " + size + "); the walk is off, the per-player bridge runs");
				return false;
			}
			Console.WriteLine("[PLAYER] update-all: walk layout ok (size " + size + ", state at " + WalkStateOffset + ")");
			_walkSize = size;
			return true;
		}
		catch (Exception e)
		{
			Console.WriteLine("[PLAYER] update-all: walk layout check threw " + e.GetType().Name + "; the walk is off, the per-player bridge runs");
			return false;
		}
	}

	private static byte* WalkMemory(int depth)
	{
		if (_walkMemory[depth] == IntPtr.Zero)
		{
			// The walk header plus the entry state (trs_player_update_all_layout, read by CheckWalkLayout before any walk),
			// then a 256-byte canary the walk must never write.
			int size = _walkSize;
			IntPtr memory = Marshal.AllocHGlobal(size + 256);
			new Span<byte>((void*)memory, size + 256).Clear();
			new Span<byte>((byte*)memory + size, 256).Fill(0xAB);
			_walkMemory[depth] = memory;
		}
		return (byte*)_walkMemory[depth];
	}

	private static void CountPlayer(Player p, ref int num, ref int num2)
	{
		// pristine UpdateWorld_Players: after Update(i) returns, `if (player[i].active && !player[i].ghost) { num++; if sleeping... }`.
		if (p.active && !p.ghost)
		{
			num++;
			if (p.sleeping.FullyFallenAsleep) num2++;
		}
	}

	/// The status of a walk call whose memory canary changed: the walk memory was written outside its header.
	private const int StatusCanary = -300;

	/// One walk call. A changed canary (bytes past the walk header) is reported as StatusCanary: the walk is then aborted.
	private static int CallWalk(int depth, byte* walk, NativePlayerHostResult* result, byte* active, NativePlayerWorldInput* input, NativeNpcPlayer* players, NativeNpcPeer* peers, NativePlayerProjectilePeer* projectiles, NativeNpcCommand* command)
	{
		// Plan 70 8d2e part B: the native store must hold the banks as the managed side has them before the walk reads them (the
		// bank rows are read natively by units 30, 14 and 37): bind the occupied slots, flush the borrowed chests.
		ChestBridge.BeforeNative();
		uint outerStale = *_stale; // the walk packs its tables before each call
		*_stale = 0;
		int status = trs_player_update_all(walk, result, active, input, players, PlayerSlots, peers, NpcSlots, projectiles, ProjectileSlots, command);
		*_stale = outerStale;
		if (!WalkCanaryOk(depth)) return StatusCanary;
		return status;
	}

	private static void RunUpdateAll(int depth, ref int num, ref int num2)
	{
		EnsureContext();
		byte* active = stackalloc byte[255];
		for (int i = 0; i < 255; i++) active[i] = (byte)(Main.player[i] != null && Main.player[i].active ? 1 : 0);
		byte* walk = WalkMemory(depth);
		*(int*)walk = 0;          // slot
		*((int*)walk + 1) = 0;    // phase (W_NEXT)
		*((int*)walk + 2) = -1;   // failed slot
		NativePlayerState* state = (NativePlayerState*)(walk + WalkStateOffset);
		NativePlayerHostResult* host = Buffer<NativePlayerHostResult>(1, depth);
		NativeNpcCommand command = default;
		NativePlayerWorldInput input = BuildInput();
		int slot = -1;     // the slot whose entry is running (-1 between slots)
		int resume = 0;    // the next slot to visit
		fixed (NativeNpcPlayer* players = _players)
		fixed (NativeNpcPeer* peers = _peers)
		fixed (NativePlayerProjectilePeer* projectiles = _projectiles)
		{
			int status = CallWalk(depth, walk, null, active, &input, players, peers, projectiles, &command);
			while (true)
			{
				if (status == StatusCanary)
				{
					WalkAbort(slot, resume, ref num, ref num2);
					return;
				}
				if (status != 0)
				{
					// The walk reports a failed slot (the state is restored; the managed body runs for it) and moves on.
					// The managed body runs at the depth the pristine loop runs at (the walk's own depth is not held).
					_depth--;
					try { SlotFailed(*((int*)walk + 2), status, ref num, ref num2); }
					finally { _depth++; }
					slot = -1;
					status = CallWalk(depth, walk, null, active, &input, players, peers, projectiles, &command);
					continue;
				}
				if (command.Kind == WalkDone) return;
				if (command.Kind == WalkSnapshot)
				{
					slot = command.Ints[0];
					Player p = Main.player[slot];
					// The per-entry start: the context rows, then the player's record, facts, statics and RNG (RunNative's Pack).
					EnsureContext();
					*host = default;
					Pack(p, ref host->Record);
					PackFacts(p, ref host->Facts);
					PackStatics(p, ref host->Statics);
					host->Rng = NpcBridge.ReadRng();
					host->RecordChanged = 1;
					_walkBefore = host->Record;
					_walkBeforeStatics = host->Statics;
					_walkBeforeRng = host->Rng;
					_bodySegmentsSeen = 0;
					_bodyLastPhase = -1;
					status = CallWalk(depth, walk, host, active, &input, players, peers, projectiles, &command);
					continue;
				}
				if (command.Kind == WalkCommit)
				{
					int s = command.Ints[0];
					Player p = Main.player[s];
					// The end of the entry: the pump's write-back (RunPumpAt's loop top), then the counts of the slot.
					NpcBridge.WriteRng(ref state->Rng);
					ApplyStatics(p, ref state->Statics);
					Apply(p, ref state->Record);
					for (int k = 0; k < 5; k++) if ((_bodySegmentsSeen & (1 << k)) != 0) _bodySegmentRuns[k]++;
					_native[PlayerEntry.Update]++;
					CountPlayer(p, ref num, ref num2);
					slot = -1;
					resume = s + 1;
					status = CallWalk(depth, walk, null, active, &input, players, peers, projectiles, &command);
					continue;
				}
				// An entry command: RunPumpAt's loop body, then the command runs and the host answers with the packed player.
				Player q = Main.player[slot];
				NpcBridge.WriteRng(ref state->Rng);
				ApplyStatics(q, ref state->Statics);
				Apply(q, ref state->Record);
				_bodyLastPhase = state->Phase;
				_bodySegmentsSeen |= 1 << BodySegment(state->Phase);
				*host = default;
				bool ran;
				try { ran = Execute(q, ref command, host); }
				catch (Exception) { ran = false; host->Status = -100; }
				if (!ran && host->Status == 0) host->Status = StatusUnsupported;
				if (command.Kind == NpcCommandKind.Call && command.Ints[0] == PlayerCall.ReadInput) state->Input = BuildInput();
				if (_contextTick != Main.GameUpdateCount) EnsureContext();
				Pack(q, ref host->Record);
				host->RecordChanged = 1;
				PackFacts(q, ref host->Facts);
				PackStatics(q, ref host->Statics);
				host->Rng = NpcBridge.ReadRng();
				status = CallWalk(depth, walk, host, active, &input, players, peers, projectiles, &command);
			}
		}
	}

	/// The walk memory was written outside its header: the walk is turned off (logged once) and the per-player bridge takes
	/// over. The slot that was running is restored from its snapshot and runs managed; every later active slot runs its
	/// `Update(i)` through the per-player bridge, with the pristine loop's try around it. Nothing after this touches the walk.
	private static void WalkAbort(int slot, int resume, ref int num, ref int num2)
	{
		_walkLayout = -1;
		if (_walkAbortLogged == false)
		{
			_walkAbortLogged = true;
			Console.WriteLine("[PLAYER] update-all: walk memory overrun detected (canary); the walk is off, the per-player bridge runs the rest of the tick");
		}
		int from = resume;
		if (slot >= 0)
		{
			_depth--;
			try { SlotFailed(slot, StatusCanary, ref num, ref num2); }
			finally { _depth++; }
			from = slot + 1;
		}
		_depth--;
		try
		{
			for (int i = from; i < 255; i++)
			{
				Player p = Main.player[i];
				if (p == null || !p.active) continue;
				try
				{
					p.Update(i);
					CountPlayer(p, ref num, ref num2);
				}
				catch (Exception)
				{
					if (!Main.ignoreErrors) throw;
				}
			}
		}
		finally { _depth++; }
	}

	private static bool _walkAbortLogged;

	/// A failed slot: the state of the slot goes back to its snapshot (RunNative's failure path), then the managed Update body
	/// runs for it inside the pristine loop's try (`catch { if (!ignoreErrors) throw; }`).
	private static void SlotFailed(int s, int status, ref int num, ref int num2)
	{
		Player p = Main.player[s];
		_failures[PlayerEntry.Update]++;
		for (int k = 0; k < 5; k++) if ((_bodySegmentsSeen & (1 << k)) != 0) _bodySegmentRuns[k]++;
		_bodySegmentFailures[BodySegment(Math.Max(0, _bodyLastPhase))]++;
		Apply(p, ref _walkBefore);
		ApplyStatics(p, ref _walkBeforeStatics);
		NpcBridge.WriteRng(ref _walkBeforeRng);
		trs_player_native_failed(PlayerEntry.Update, p.whoAmI);
		if (_failedEntries.Add(PlayerEntry.Update))
			Console.WriteLine("[PLAYER] update-all: slot " + s + " failed (status " + status + "); running managed (logged once)");
		try
		{
			_updateManagedBody.Invoke(p, new object[] { s });
			CountPlayer(p, ref num, ref num2);
		}
		catch (Exception)
		{
			if (!Main.ignoreErrors) throw;
		}
	}
}
