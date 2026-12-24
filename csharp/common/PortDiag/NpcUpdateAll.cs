using System;
using System.Runtime.InteropServices;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 31 (plans/56-npc-module-roadmap.md N31-002): the one-call NPC update, the host side of
// rust/crates/terraria_rs/src/npc/update_all.rs. The rewriter mode npc-unit-boundaries guards Main.UpdateWorld_NPCs's
// slot loop with `if (!NpcBridge.UpdateAll(ref anyActiveBossNPC)) { <the pristine loop> }`. UpdateAll returns false
// (and the pristine loop runs, each UpdateNPC through its per-NPC hook) unless the walk is switched on and entry 16
// is native. The walk answers commands in a loop:
//  - begin: the 200 active flags;
//  - WalkSnapshot(slot): whoAmI for the inactive slots skipped since the last one (pristine UpdateNPC's only effect on
//    them), then the context tables (EnsureContext, as at a pump start), the record, Main.rand and the input;
//  - every other command: exactly the per-NPC loop (RunUpdatePump): Main.rand and the staged record applied, Execute,
//    repack. A host-side failure restores the slot to its snapshot, runs the managed UpdateNPC and answers with
//    WalkAbandon = 1;
//  - WalkCommit(slot): the finished record and stream applied once; the boss check of the pristine loop; the later
//    active flags refreshed (an NPC spawned into a later slot is updated this tick);
//  - WalkFallback(slot): a native error: restore, managed UpdateNPC, boss check, refresh.
// A failure of the walk itself (a native status, never seen) finishes the remaining slots with the pristine loop.
// Switch: NPC_ONE_CALL=1 on, NPC_ONE_CALL=0 off; unset = OneCallDefault (under NPC_LIVE only).

[StructLayout(LayoutKind.Sequential, Pack=1)]
internal struct NativeNpcUpdateAllState
{
	internal uint Version;
	internal int Slot;
	internal uint Phase, Complete, Snapshots, Commits, Fallbacks, Skipped;
	internal int LastError;
	internal NativeNpcAiState Inner;
}

internal static unsafe partial class NpcBridge
{
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_npc_update_all(NativeNpcUpdateAllState* state, NativeNpcHostResult* host, byte* active, int count, NativeNpcAiInput* input, NativeNpcPlayer* players, int playerCount, NativeNpcPeer* npcs, int npcCount, out NativeNpcCommand command);

	/// The walk's default when NPC_ONE_CALL is unset (NPC_LIVE runs only).
	private const bool OneCallDefault = true;
	private static readonly bool _oneCall = PortDiagEnv.Get("NPC_ONE_CALL") == "1" || (PortDiagEnv.Get("NPC_ONE_CALL") != "0" && OneCallDefault);
	private static IntPtr _walkStateMemory;
	private static byte[] _walkActive;
	private static long _walkCalls, _walkSlots, _walkSkipped, _walkFallbacks, _walkAbandons, _walkAborts;
	private static bool _walkFailureLogged;

	internal static string WalkSummary() => "[NPC] walk: " + (PortDiagEnv.NpcLive && _oneCall ? "on" : "off") + " calls=" + _walkCalls + " slots=" + _walkSlots + " skipped=" + _walkSkipped
		+ " fallbacks=" + _walkFallbacks + " abandons=" + _walkAbandons + " aborts=" + _walkAborts;

	/// Main.UpdateWorld_NPCs's slot loop, natively. False when the walk is off or entry 16 is not native (the caller runs
	/// the pristine loop).
	internal static bool UpdateAll(ref bool anyActiveBossNPC)
	{
		if (!PortDiagEnv.NpcLive || !_oneCall) return false;
		if (_updateOff || !UpdateReady() || !UnitRouted(NpcEntry.UpdateNpc) || !SpawnReady()) return false;
		_walkCalls++;
		RunWalk(ref anyActiveBossNPC);
		return true;
	}

	private static void RefreshWalkActive(int from)
	{
		for (int i = from; i < NpcSlots; i++) { NPC n = Main.npc[i]; _walkActive[i] = B(n != null && n.active); }
	}

	private static void WalkSkip(int from, int to)
	{
		for (int k = from; k < to && k < NpcSlots; k++)
		{
			Main.npc[k].whoAmI = k; // pristine UpdateNPC on an inactive NPC: whoAmI = i, return
			_updNative[NpcEntry.UpdateNpc]++;
			_walkSkipped++;
		}
	}

	private static void WalkBossCheck(int k, ref bool anyActiveBossNPC)
	{
		NPC n = Main.npc[k];
		if (n.active && (n.boss || NPCID.Sets.DangerThatPreventsOtherDangers[n.type])) anyActiveBossNPC = true;
	}

	/// The managed UpdateNPC body for one slot, with the pristine loop's exception handling.
	private static void WalkManaged(int k)
	{
		try { CallDelegate<Action<NPC, int>>("UpdateNPCCSharp", typeof(int))(Main.npc[k], k); }
		catch (Exception)
		{
			if (!Main.ignoreErrors) throw;
			Main.npc[k] = new NPC();
		}
	}

	private static void WalkRestoreAndRunManaged(NPC npc, int slot, ref NativeNpcRecord before, ref NativeNpcRng rngBefore, string why)
	{
		_updFailures[NpcEntry.UpdateNpc]++;
		_updManaged[NpcEntry.UpdateNpc]++;
		Apply(npc, ref before);
		WriteRng(ref rngBefore);
		if (_failedEntries.Add(NpcEntry.UpdateNpc))
			Console.WriteLine("[NPC] native update entry 16 failed in the walk (type " + npc.type + "): " + why + "; running managed (logged once per entry)");
		WalkManaged(slot);
	}

	/// Step 11f: a command that neither reads nor changes the NPC object or Main.rand, answered from the native record: nothing
	/// is applied or repacked. (Most CALLs do not get here at all: npc/update/nested.rs answers them natively.)
	private static bool WalkQuick(NPC npc, ref NativeNpcCommand c, ref NativeNpcRecord r, ref NativeNpcAiInput input, ref NativeNpcHostResult host)
	{
		if (c.Kind == NpcCommandKind.Service)
		{
			switch (c.Ints[0])
			{
				case ServiceSetGravity: SetGravity(c.Floats[0]); input.Gravity = c.Floats[0]; return true;
				case Unit1ServiceFakeNetOffset:
				{
					bool handled = false;
					ServiceUnit1(npc, ref c, ref host, ref handled);
					return handled;
				}
				case Unit1ServiceWetCollision:
					SetBool(ref host, Collision.WetCollision(new Microsoft.Xna.Framework.Vector2(r.PositionX, r.PositionY), r.Width, r.Height));
					return true;
			}
			return false;
		}
		if (c.Kind != NpcCommandKind.Call) return false;
		switch (c.Ints[0])
		{
			case NpcCall.IsTileLoaded: SetBool(ref host, WorldGen.IsTileLoaded(c.Ints[1], c.Ints[2])); return true;
			// NPC.CheckDialogue looks for a dialogue every tenth tick and otherwise only checks the one it has.
			case NpcCall.CheckDialogue: return (Main.GameUpdateCount + r.WhoAmI) % 10 != 0L && npc.nextDialogue == null;
			default: return false;
		}
	}

	private const int HostHeaderBytes = 16; // NativeNpcHostResult before Record

	private static void RunWalk(ref bool anyActiveBossNPC)
	{
		if (_walkActive == null) _walkActive = new byte[NpcSlots];
		if (_walkStateMemory == IntPtr.Zero) _walkStateMemory = Marshal.AllocHGlobal(sizeof(NativeNpcUpdateAllState));
		NativeNpcUpdateAllState* st = (NativeNpcUpdateAllState*)_walkStateMemory;
		EnsureContext();
		RefreshWalkActive(0);
		int lastDone = -1, slotSteps = 0, status;
		bool inSlot = false;
		NPC cur = null;
		NativeNpcRecord before = default, last = default; // last: the record as Rust got it
		NativeNpcRng rngBefore = default, rngHeld = default; // rngHeld: Main.rand as last read
		NativeNpcAiInput input = default;
		byte* hostMemory = stackalloc byte[sizeof(NativeNpcHostResult)];
		NativeNpcHostResult* hostAt = (NativeNpcHostResult*)hostMemory;
		ref NativeNpcHostResult host = ref *hostAt;
		NativeNpcCommand command;
		fixed (byte* active = _walkActive)
		fixed (NativeNpcPlayer* players = _players)
		fixed (NativeNpcPeer* peers = _peers)
		{
			status = trs_npc_update_all(st, null, active, NpcSlots, null, players, PlayerSlots, peers, NpcSlots, out command);
			while (status == 0 && command.Kind != NpcCommandKind.Done)
			{
				int slot = st->Slot;
				if (slot < 0 || slot >= NpcSlots || command.Kind >= NpcCommandKind.WalkSnapshot && command.Ints[0] != slot) { status = -110; break; }
				trs_mem_zero(hostMemory, (UIntPtr)HostHeaderBytes); // the record and the stream are written below, or not read
				host.Record.Ext = 0;
				switch (command.Kind)
				{
					case NpcCommandKind.WalkSnapshot:
						WalkSkip(lastDone + 1, slot);
						cur = Main.npc[slot];
						EnsureContext();
						Pack(cur, ref before);
						rngBefore = rngHeld = ReadRng();
						input = BuildInput(cur);
						Copy(&hostAt->Record, &before, sizeof(NativeNpcRecord)); Copy(&last, &before, sizeof(NativeNpcRecord));
						host.RecordChanged = 1; host.Rng = rngBefore;
						slotSteps = 0;
						inSlot = true;
						_walkSlots++;
						break;
					case NpcCommandKind.WalkCommit:
					{
						WriteRngMoved(ref st->Inner.Rng, ref rngHeld);
						ApplyChanged(cur, ref st->Inner.Record, ref last);
						_updNative[NpcEntry.UpdateNpc]++;
						WalkBossCheck(slot, ref anyActiveBossNPC);
						lastDone = slot;
						inSlot = false;
						RefreshWalkActive(slot + 1);
						break;
					}
					case NpcCommandKind.WalkFallback:
						_walkFallbacks++;
						inSlot = false;
						WalkRestoreAndRunManaged(cur, slot, ref before, ref rngBefore, "status=" + command.Ints[1]);
						WalkBossCheck(slot, ref anyActiveBossNPC);
						lastDone = slot;
						RefreshWalkActive(slot + 1);
						break;
					default:
					{
						if (WalkQuick(cur, ref command, ref st->Inner.Record, ref input, ref host))
						{
							host.Rng = st->Inner.Rng;
							host.Reserved1 = B(_contextTick != Main.GameUpdateCount);
							slotSteps++;
							break;
						}
						// One command of the slot's pump: the per-NPC loop's contract (RunUpdatePump).
						WriteRngMoved(ref st->Inner.Rng, ref rngHeld);
						ApplyChanged(cur, ref st->Inner.Record, ref last);
						bool ok;
						string why = null; // made only on a failure: this runs for every command
						if (++slotSteps > MaxSteps) { ok = false; why = "too many steps"; }
						else
						{
							try { ok = Execute(cur, ref command, ref host); if (!ok) why = "unsupported command=" + command.Kind; }
							catch (Exception e) { ok = false; why = "command=" + command.Kind + " " + e.GetType().Name + ": " + e.Message; }
						}
						if (!ok)
						{
							why ??= "command=" + command.Kind;
							_walkAbandons++;
							inSlot = false;
							WalkRestoreAndRunManaged(cur, slot, ref before, ref rngBefore, why);
							WalkBossCheck(slot, ref anyActiveBossNPC);
							lastDone = slot;
							RefreshWalkActive(slot + 1);
							host = default;
							host.WalkAbandon = 1;
							break;
						}
						Pack(cur, ref host.Record);
						Copy(&last, &hostAt->Record, sizeof(NativeNpcRecord));
						host.RecordChanged = 1;
						host.Rng = rngHeld = ReadRng();
						// The input and the players as an entry's own pump would build them now, for the entries answered natively. The NPC
						// table is repacked only when an entry needs it (RunUpdatePump, or the next slot's snapshot): Reserved1 says it is old.
						int call = command.Kind == NpcCommandKind.Call ? command.Ints[0] : -1;
						if (call != NpcCall.FindFrame && call != NpcCall.CheckActive) input = BuildInput(cur);
						bool stale = _contextTick != Main.GameUpdateCount;
						if (stale && call != NpcCall.CheckActive) PackPlayers();
						host.Reserved1 = B(stale);
						break;
					}
				}
				status = trs_npc_update_all(st, hostAt, active, NpcSlots, &input, players, PlayerSlots, peers, NpcSlots, out command);
			}
		}
		if (status == 0 && st->Complete != 0) { WalkSkip(lastDone + 1, NpcSlots); return; }
		// The walk itself failed (never expected): finish the remaining slots with the pristine loop's body.
		_walkAborts++;
		if (inSlot && cur != null) { Apply(cur, ref before); WriteRng(ref rngBefore); }
		if (!_walkFailureLogged) { _walkFailureLogged = true; Console.WriteLine("[NPC] one-call walk aborted at slot " + st->Slot + " (status=" + status + "); the rest of the tick runs per NPC (logged once)"); }
		for (int k = lastDone + 1; k < NpcSlots; k++)
		{
			try
			{
				Main.npc[k].UpdateNPC(k);
				WalkBossCheck(k, ref anyActiveBossNPC);
			}
			catch (Exception)
			{
				if (!Main.ignoreErrors) throw;
				Main.npc[k] = new NPC();
			}
		}
	}
}
