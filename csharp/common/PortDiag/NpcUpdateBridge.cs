using System;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// ABI 30 (plans/56-npc-module-roadmap.md, N30-001): the update pump, the host side of
// rust/crates/terraria_rs/src/npc/update.rs. The rewriter mode npc-unit-boundaries turns every entry method of the NPC
// tick (UpdateNPC, the UpdateNPC_* helpers, UpdateCollision, the water checks, CheckActive, StrikeNPC_Inner,
// checkDead, DoDeathEvents, GetHurtByOtherNPCs, Player.Update_NPCCollision) into a wrapper over its managed body
// (<Name>CSharp) that calls one of the RunUnit* hooks below. A hook runs the native pump when NPC_LIVE=1 (or
// RUST_LIVE=1), NPC_UPDATE_OFF is not 1 and trs_npc_update_route admits the entry; otherwise, and on any native
// failure (the NPC record and Main.rand are restored first, logged once per entry), it runs the managed body.
// Units add their presentation and service ids in their own files (NpcUnit<N><Name>.cs) as implementations of the
// PresentationUnit<N> / ServiceUnit<N> partials declared here.

/// Entry ids, numbered once in npc/update.rs (NPC_ENTRY_*). The rewriter writes these names into the wrappers.
internal static class NpcEntry
{
	internal const int SelfTest = 1;
	internal const int UpdateNpc = 16;
	internal const int BuffFlagsReset = 32, BuffSetFlags = 33, SoulDrain = 34, BuffClearExpired = 35, BloodMoon = 36, BuffApplyDots = 37, CheckLifeRegen = 38;
	internal const int UpdateCollision = 48;
	internal const int WaterCollision = 64, LavaCollision = 65, CheckDrowning = 66, RemoveWaterPerishable = 67;
	internal const int CheckActive = 80, UpdateTrails = 81;
	internal const int Strike = 96, CheckDead = 97;
	internal const int DoDeathEvents = 112, DeathEventsBeforeLoot = 113;
	internal const int PlayerContact = 128, HurtByOtherNpcs = 129;
	// ABI 31: spawning (NpcSpawnBridge.cs)
	internal const int SpawnNpc = 144, SpawnSelfTest = 145;
	internal const int FindSpawnTile = 160, PostCheckSpawnTile = 161, SetSpawnFlagsForTile = 162, SpawnOnPlayer = 163, SpawnBoss = 164, SpawnWof = 165, SpawnSkeletron = 166;
	internal const int SpawnAnNpc = 176;
	internal const int Slots = 240; // 15 units * 16
}

/// CALL ids (NPC_CMD_CALL ints[0]), numbered once in npc/update.rs (NPC_CALL_*).
internal static class NpcCall
{
	internal const int Ai = 0, BuffFlagsReset = 1, BuffSetFlags = 2, SoulDrain = 3, BuffClearExpired = 4, BuffApplyDots = 5, BuffApplyVfx = 6, BloodMoon = 7,
		CheckLifeRegen = 8, UpdateCollision = 9, WaterCollision = 10, LavaCollision = 11, CheckDrowning = 12, RemoveWaterPerishable = 13, CheckActive = 14,
		UpdateTrails = 15, CheckDead = 16, HurtByOtherNpcs = 17, UpdateNetworkCode = 18, FindFrame = 19, UpdateAltTexture = 20, CastLights = 21,
		TeleportVisuals = 22, CritterSounds = 23, IdleSounds = 24, TryPortalJumping = 25, CheckDialogue = 26, SyncUniqueTownData = 27, HitEffect = 28,
		NpcLoot = 29, CatchableImmunity = 30, DoDeathEvents = 31, DeathEventsBeforeLoot = 32, UpdateGravity = 33, SwitchTiles = 34, IsTileLoaded = 35,
		SelfTestNop = 63;
	// ABI 31: spawn CALLs (NpcSpawnBridge.ExecuteSpawnCall)
	internal const int FindSpawnTile = 64, PostCheckSpawnTile = 65, SetSpawnFlagsForTile = 66, SpawnAnNpc = 67, SpawnBoss = 68, SpawnSkeletron = 69;
}

internal static unsafe partial class NpcBridge
{
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_npc_update_route(int entry);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_npc_update_start(NativeNpcCommand* args, NativeNpcRecord* record, NativeNpcAiInput* input, NativeNpcRng* rng, NativeNpcPlayer* players, int playerCount, NativeNpcPeer* npcs, int npcCount, out NativeNpcAiState state, out NativeNpcCommand command);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_npc_update_resume(NativeNpcAiState* state, NativeNpcHostResult* host, NativeNpcPlayer* players, int playerCount, NativeNpcPeer* npcs, int npcCount, out NativeNpcAiState outputState, out NativeNpcCommand command);

	internal static bool _updateOff = PortDiagEnv.Get("NPC_UPDATE_OFF") == "1";
	private static int _updateReady = -1; // -1 not checked, 0 disabled, 1 ready
	private static readonly sbyte[] _updRoute = new sbyte[NpcEntry.Slots]; // 0 unknown, 1 native, 2 managed
	internal static readonly long[] _updNative = new long[NpcEntry.Slots], _updManaged = new long[NpcEntry.Slots], _updFailures = new long[NpcEntry.Slots];
	private static readonly HashSet<int> _failedEntries = new HashSet<int>();

	// ---------------------------------------------------------------------------------------------------------------
	// The hooks the rewritten wrappers call. Each costs one cached flag check in the default arm.

	internal static void RunUnitVoid(NPC npc, int entry, Action managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(); return; }
		NativeNpcCommand args = default;
		if (!TryUnit(npc, entry, ref args, out _)) managed();
	}

	internal static void RunUnitInt(NPC npc, int entry, int a, Action<int> managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(a); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a;
		if (!TryUnit(npc, entry, ref args, out _)) managed(a);
	}

	internal static void RunUnitBool(NPC npc, int entry, bool a, Action<bool> managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(a); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a ? 1 : 0;
		if (!TryUnit(npc, entry, ref args, out _)) managed(a);
	}

	internal static bool RunUnitBoolRet(NPC npc, int entry, bool a, Func<bool, bool> managed)
	{
		if (!PortDiagEnv.NpcLive) return managed(a);
		NativeNpcCommand args = default;
		args.Ints[0] = a ? 1 : 0;
		if (!TryUnit(npc, entry, ref args, out NativeNpcCommand done)) return managed(a);
		return done.Ints[0] != 0;
	}

	internal static bool RunUnitRetBool(NPC npc, int entry, Func<bool> managed)
	{
		if (!PortDiagEnv.NpcLive) return managed();
		NativeNpcCommand args = default;
		if (!TryUnit(npc, entry, ref args, out NativeNpcCommand done)) return managed();
		return done.Ints[0] != 0;
	}

	internal static void RunUnitPlayer(NPC npc, int entry, Player player, Action<Player> managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(player); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = player == null ? -1 : player.whoAmI;
		if (!TryUnit(npc, entry, ref args, out _)) managed(player);
	}

	/// StrikeNPC_Inner(Damage, knockBack, hitDirection, crit, fromNet, owner) -> damage.
	internal static int RunStrike(NPC npc, int damage, float knockBack, int hitDirection, bool crit, bool fromNet, int owner, Func<int, float, int, bool, bool, int, int> managed)
	{
		if (!PortDiagEnv.NpcLive) return managed(damage, knockBack, hitDirection, crit, fromNet, owner);
		NativeNpcCommand args = default;
		args.Ints[0] = damage; args.Ints[1] = hitDirection; args.Ints[2] = crit ? 1 : 0; args.Ints[3] = fromNet ? 1 : 0; args.Ints[4] = owner; args.Floats[0] = knockBack;
		if (!TryUnit(npc, NpcEntry.Strike, ref args, out NativeNpcCommand done)) return managed(damage, knockBack, hitDirection, crit, fromNet, owner);
		return done.Ints[0];
	}

	/// GetHurtByOtherNPCs(bool[] acceptableNPCIDs): native only for the two sets pristine passes.
	internal static void RunHurtByOthers(NPC npc, bool[] acceptable, Action<bool[]> managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(acceptable); return; }
		int set = acceptable == NPCID.Sets.AllNPCs ? 0 : acceptable == NPCID.Sets.HurtingBees ? 1 : -1;
		NativeNpcCommand args = default;
		args.Ints[0] = set;
		if (set < 0 || !TryUnit(npc, NpcEntry.HurtByOtherNpcs, ref args, out _)) managed(acceptable);
	}

	/// Player.Update_NPCCollision(): no NPC record; the player's state goes in the args (npc/update.rs).
	internal static void RunPlayerContact(Player player, Action managed)
	{
		if (!PortDiagEnv.NpcLive) { managed(); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = player.whoAmI;
		int bits = 0;
		if (player.creativeGodMode) bits |= 1;
		if (player.immune) bits |= 2;
		if (player.turtleThorns) bits |= 4;
		if (player.resistCold) bits |= 8;
		if (player.longInvince) bits |= 16;
		if (player.cactusThorns) bits |= 32;
		args.Ints[1] = bits; args.Ints[2] = player.dash; args.Ints[3] = player.eocHit; args.Ints[4] = player.eocDash; args.Ints[5] = player.shieldParryTimeLeft; args.Ints[6] = player.direction;
		int cooldowns = 0;
		for (int k = 0; k < player.hurtCooldowns.Length && k < 32; k++) if (player.hurtCooldowns[k] == 0) cooldowns |= 1 << k;
		args.Ints[7] = cooldowns;
		args.Floats[0] = player.thorns; args.Floats[1] = (float)player.luck;
		if (!TryUnit(null, NpcEntry.PlayerContact, ref args, out _)) managed();
	}

	// ---------------------------------------------------------------------------------------------------------------

	private static bool TryUnit(NPC npc, int entry, ref NativeNpcCommand args, out NativeNpcCommand done)
	{
		done = default;
		if (_updateOff || !UpdateReady() || !UnitRouted(entry) || !RunUnitNative(npc, entry, ref args, out done))
		{
			if (entry >= 0 && entry < NpcEntry.Slots) _updManaged[entry]++;
			return false;
		}
		_updNative[entry]++;
		return true;
	}

	private static bool UnitRouted(int entry)
	{
		if (entry < 0 || entry >= _updRoute.Length) return false;
		sbyte r = _updRoute[entry];
		if (r == 0) { r = (sbyte)(trs_npc_update_route(entry) != 0 ? 1 : 2); _updRoute[entry] = r; }
		return r == 1;
	}

	private static bool UpdateReady()
	{
		if (_updateReady >= 0) return _updateReady == 1;
		_updateReady = 0;
		try
		{
			if (!Ready()) return false; // the shared layout check, record round trip and AI pump self-check
			if (!UpdatePumpSelfCheck()) return false;
			_updateReady = 1;
			return true;
		}
		catch (Exception e)
		{
			Console.WriteLine("[NPC] update startup failed, the NPC update stays managed: " + e.GetType().Name + ": " + e.Message);
			_updateReady = 0;
			return false;
		}
	}

	// Entry 1 on a temporary NPC: Rust draws Next(100), yields the echo service (which draws Main.rand.Next() from the
	// shared stream), then the no-op CALL (answers draw + 1), then DONE with the draw. Main.rand is restored after.
	private static bool UpdatePumpSelfCheck()
	{
		UnifiedRandom rand = Main.rand;
		int[] saved = new int[56];
		if (!UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved)) { Console.WriteLine("[NPC] update pump self-check: Main.rand state unreadable"); return false; }
		bool ok = false;
		string detail = "";
		UnifiedRandomBridge.BeginSuppressed();
		try
		{
			UnifiedRandom reference = new UnifiedRandom(0);
			UnifiedRandomBridge.WriteManagedState(reference, savedInext, saved);
			int expectedDraw = reference.Next(100);
			int expectedServiceDraw = reference.Next();
			NPC npc = new NPC();
			npc.SetDefaults(1);
			npc.whoAmI = NpcSlots - 1;
			_selfTestServiceDraw = int.MinValue;
			NativeNpcCommand args = default;
			int status = RunUpdatePump(npc, NpcEntry.SelfTest, ref args, out NativeNpcCommand done, out ushort lastKind, out int executed);
			ok = status == 0 && executed == 2 && done.Ints[0] == expectedDraw && npc.localAI[1] == expectedDraw + 1 && _selfTestServiceDraw == expectedServiceDraw;
			detail = "status=" + status + " executed=" + executed + " draw=" + done.Ints[0] + "/" + expectedDraw + " call=" + npc.localAI[1] + " serviceDraw=" + _selfTestServiceDraw + "/" + expectedServiceDraw;
		}
		finally
		{
			UnifiedRandomBridge.EndSuppressed();
			UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
		}
		Console.WriteLine(ok ? "[NPC] update pump self-check ok (" + detail + ")" : "[NPC] update pump self-check FAILED (" + detail + "); the NPC update stays managed");
		return ok;
	}

	// Run one entry natively. On failure the NPC and Main.rand are restored and the caller runs the managed body; host
	// side effects already executed (a CALL, a sound, a spawn) cannot be undone, which is why a failure is logged once
	// per entry and counted.
	[System.Runtime.CompilerServices.SkipLocalsInit]
	private static bool RunUnitNative(NPC npc, int entry, ref NativeNpcCommand args, out NativeNpcCommand done)
	{
		byte* beforeMemory = stackalloc byte[sizeof(NativeNpcRecord)];
		ref NativeNpcRecord before = ref *(NativeNpcRecord*)beforeMemory;
		before.Ext = 0; // Pack writes all the rest
		if (npc != null) Pack(npc, ref before);
		NativeNpcRng rngBefore = ReadRng();
		int status; ushort kind = 0; int executed = 0; Exception error = null;
		done = default;
		try { status = RunUpdatePump(npc, entry, ref args, out done, out kind, out executed, npc == null ? null : (NativeNpcRecord*)beforeMemory); }
		catch (Exception e) { status = -100; error = e; }
		// No peer-row refresh here (RunNative refreshes after the AI only): refreshing after a unit made the peers fresher
		// than ABI 29's and changed the census hash with nothing else changed (the trails port is hash-neutral without it).
		if (status == 0) return true;
		_updFailures[entry]++;
		if (npc != null) Apply(npc, ref before);
		WriteRng(ref rngBefore);
		if (_failedEntries.Add(entry))
			Console.WriteLine("[NPC] native update entry " + entry + " failed" + (npc == null ? "" : " (type " + npc.type + ")") + ": status=" + status + " command=" + kind + " executed=" + executed + (error == null ? "" : " " + error.GetType().Name + ": " + error.Message) + "; running managed (logged once per entry)");
		return false;
	}

	/// The update pump loop (RunPump's twin). `npc` is null for the contact entry: the record is all zero and nothing is
	/// applied or repacked. Returns 0 when the entry finished; `done` is the DONE command (the return value).
	[System.Runtime.CompilerServices.SkipLocalsInit]
	private static int RunUpdatePump(NPC npc, int entry, ref NativeNpcCommand args, out NativeNpcCommand done, out ushort lastKind, out int executed, NativeNpcRecord* packed = null)
	{
		if (entry != NpcEntry.CheckActive) EnsureContext();
		else if (_contextTick != Main.GameUpdateCount) PackPlayers(); // it reads no other NPC (step 11f)
		executed = 0;
		lastKind = 0;
		done = default;
		args.Kind = (ushort)entry;
		byte* recordMemory = stackalloc byte[sizeof(NativeNpcRecord)];
		ref NativeNpcRecord record = ref *(NativeNpcRecord*)recordMemory;
		record.Ext = 0;
		byte* hostMemory = stackalloc byte[sizeof(NativeNpcHostResult)];
		NativeNpcHostResult* hostAt = (NativeNpcHostResult*)hostMemory;
		ref NativeNpcHostResult host = ref *hostAt;
		if (packed != null) Copy(recordMemory, packed, sizeof(NativeNpcRecord)); // just packed by the caller
		else if (npc != null) Pack(npc, ref record);
		else { trs_mem_zero(recordMemory, (UIntPtr)sizeof(NativeNpcRecord)); record.WhoAmI = -1; }
		NativeNpcAiInput input = BuildInput(npc);
		NativeNpcRng rng = ReadRng();
		fixed (NativeNpcPlayer* players = _players)
		fixed (NativeNpcPeer* peers = _peers)
		fixed (NativeNpcCommand* a = &args)
		{
			int status = trs_npc_update_start(a, (NativeNpcRecord*)recordMemory, &input, &rng, players, PlayerSlots, peers, NpcSlots, out NativeNpcAiState state, out NativeNpcCommand command);
			int steps = 0;
			while (status == 0)
			{
				lastKind = command.Kind;
				WriteRngMoved(ref state.Rng, ref rng);
				if (npc != null) ApplyChanged(npc, ref state.Record, ref record);
				if (command.Kind == NpcCommandKind.Done) { done = command; return 0; }
				if (++steps > MaxSteps) return StatusTooManySteps;
				trs_mem_zero(hostMemory, (UIntPtr)sizeof(NativeNpcHostResult));
				if (!Execute(npc, ref command, ref host)) return StatusUnsupported;
				executed++;
				if (npc != null) { Pack(npc, ref host.Record); Copy(recordMemory, &hostAt->Record, sizeof(NativeNpcRecord)); host.RecordChanged = 1; }
				host.Rng = rng = ReadRng();
				status = trs_npc_update_resume(&state, hostAt, players, PlayerSlots, peers, NpcSlots, out state, out command); // in place: Rust reads the whole state before it writes
			}
			return status;
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// CALL: the managed NPC methods a unit hands back to the host (npc/update.rs NPC_CALL_*). Private methods are
	// called through open-instance delegates created once by name; a hooked method's name is its wrapper, so an
	// admitted unit comes back native.

	private delegate void OutFloatCall(NPC npc, out float value);
	private static readonly Dictionary<string, Delegate> _callDelegates = new Dictionary<string, Delegate>();

	private static T CallDelegate<T>(string name, params Type[] parameters) where T : class
	{
		if (_callDelegates.TryGetValue(name, out Delegate d)) return d as T;
		MethodInfo method = typeof(NPC).GetMethod(name, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic, null, parameters, null);
		if (method == null) throw new MissingMethodException("NPC", name);
		d = Delegate.CreateDelegate(typeof(T), method);
		_callDelegates[name] = d;
		return d as T;
	}

	private static void CallVoid(NPC npc, string name) => CallDelegate<Action<NPC>>(name)(npc);

	private static bool ExecuteCall(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result)
	{
		int a1 = c.Ints[1];
		bool flag;
		switch (c.Ints[0])
		{
			case NpcCall.Ai: npc.AI(); InvalidateContext(); return true;
			case NpcCall.BuffFlagsReset: CallVoid(npc, "UpdateNPC_BuffFlagsReset"); return true;
			case NpcCall.BuffSetFlags: npc.UpdateNPC_BuffSetFlags(a1 != 0); return true;
			case NpcCall.SoulDrain: CallVoid(npc, "UpdateNPC_SoulDrainDebuff"); return true;
			case NpcCall.BuffClearExpired: CallVoid(npc, "UpdateNPC_BuffClearExpiredBuffs"); return true;
			case NpcCall.BuffApplyDots: CallVoid(npc, "UpdateNPC_BuffApplyDOTs"); return true;
			case NpcCall.BuffApplyVfx: CallVoid(npc, "UpdateNPC_BuffApplyVFX"); return true;
			case NpcCall.BloodMoon: CallVoid(npc, "UpdateNPC_BloodMoonTransformations"); return true;
			case NpcCall.CheckLifeRegen: CallVoid(npc, "CheckLifeRegen"); return true;
			case NpcCall.UpdateCollision: CallVoid(npc, "UpdateCollision"); return true;
			case NpcCall.WaterCollision: flag = CallDelegate<Func<NPC, bool, bool>>("Collision_WaterCollision", typeof(bool))(npc, a1 != 0); SetBool(ref result, flag); return true;
			case NpcCall.LavaCollision: flag = CallDelegate<Func<NPC, bool>>("Collision_LavaCollision")(npc); SetBool(ref result, flag); return true;
			case NpcCall.CheckDrowning: npc.CheckDrowning(); return true;
			case NpcCall.RemoveWaterPerishable: CallDelegate<Action<NPC, bool>>("TryRemovingWaterPerishableEffects", typeof(bool))(npc, a1 != 0); return true;
			case NpcCall.CheckActive: npc.CheckActive(); InvalidateContext(); return true;
			case NpcCall.UpdateTrails: CallVoid(npc, "UpdateNPC_UpdateTrails"); return true;
			case NpcCall.CheckDead: npc.checkDead(); InvalidateContext(); return true;
			case NpcCall.HurtByOtherNpcs:
			{
				bool[] set = a1 == 0 ? NPCID.Sets.AllNPCs : a1 == 1 ? NPCID.Sets.HurtingBees : null;
				if (set == null) return false;
				CallDelegate<Action<NPC, bool[]>>("GetHurtByOtherNPCs", typeof(bool[]))(npc, set);
				InvalidateContext();
				return true;
			}
			case NpcCall.UpdateNetworkCode: CallDelegate<Action<NPC, int>>("UpdateNetworkCode", typeof(int))(npc, a1); return true;
			case NpcCall.FindFrame: SimHost.CaptureEmotePre(npc); SimHost.CaptureFramePre(npc); RunFindFrameDumped(npc, npc.FindFrame); return true;
			case NpcCall.UpdateAltTexture: npc.UpdateAltTexture(); return true;
			case NpcCall.CastLights: CallVoid(npc, "UpdateNPC_CastLights"); return true;
			case NpcCall.TeleportVisuals: CallVoid(npc, "UpdateNPC_TeleportVisuals"); return true;
			case NpcCall.CritterSounds: CallVoid(npc, "UpdateNPC_CritterSounds"); return true;
			case NpcCall.IdleSounds: npc.IdleSounds(); return true;
			case NpcCall.TryPortalJumping: npc.TryPortalJumping(); return true;
			case NpcCall.CheckDialogue: CallVoid(npc, "CheckDialogue"); return true;
			case NpcCall.SyncUniqueTownData: CallDelegate<Action<NPC, int>>("TrySyncingUniqueTownNPCData", typeof(int))(npc, a1); return true;
			case NpcCall.HitEffect:
			{
				double dmg = BitConverter.Int64BitsToDouble((long)(((ulong)(uint)c.Ints[3] << 32) | (uint)c.Ints[2]));
				npc.HitEffect(a1, dmg);
				InvalidateContext();
				return true;
			}
			case NpcCall.NpcLoot: npc.NPCLoot(); InvalidateContext(); return true;
			case NpcCall.CatchableImmunity: CallVoid(npc, "SubAI_HandleTemporaryCatchableNPCPlayerInvulnerability"); return true;
			case NpcCall.DoDeathEvents:
			case NpcCall.DeathEventsBeforeLoot:
			{
				if (a1 < 0 || a1 > PlayerSlots || Main.player[a1] == null) return false;
				string name = c.Ints[0] == NpcCall.DoDeathEvents ? "DoDeathEvents" : "DoDeathEvents_BeforeLoot";
				CallDelegate<Action<NPC, Player>>(name, typeof(Player))(npc, Main.player[a1]);
				InvalidateContext();
				return true;
			}
			case NpcCall.UpdateGravity:
			{
				CallDelegate<OutFloatCall>("UpdateNPC_UpdateGravity", typeof(float).MakeByRefType())(npc, out float maxFallSpeed);
				result.FloatValue = maxFallSpeed;
				return true;
			}
			case NpcCall.SwitchTiles: flag = Collision.SwitchTiles(npc, npc.position, npc.width, npc.height, npc.oldPosition, 2); SetBool(ref result, flag); return true;
			case NpcCall.IsTileLoaded: SetBool(ref result, WorldGen.IsTileLoaded(a1, c.Ints[2])); return true;
			case NpcCall.SelfTestNop: result.IntValue = a1 + 1; return true;
			default: return false;
		}
	}

	private static void SetBool(ref NativeNpcHostResult result, bool value) { result.BoolValue = B(value); result.IntValue = value ? 1 : 0; }

	// ---------------------------------------------------------------------------------------------------------------
	// Inputs (NpcAiInput's ABI 30 tail) and NPC.gravity (private static).

	private static Action<float> _gravityWrite;
	private static Func<int> _activeRangeXField, _activeRangeYField;

	private static Func<float> _gravityRead;

	/// A compiled read of a static field (step 11d: these are read for every NPC call, and FieldInfo.GetValue is slow on Mono).
	private static Func<T> StaticReader<T>(FieldInfo field, T fallback)
	{
		if (field == null) return () => fallback;
		if (field.IsLiteral) { T constant = (T)field.GetRawConstantValue(); return () => constant; }
		var read = new System.Reflection.Emit.DynamicMethod("read_" + field.Name, typeof(T), Type.EmptyTypes, typeof(NPC), true);
		var il = read.GetILGenerator();
		il.Emit(System.Reflection.Emit.OpCodes.Ldsfld, field);
		il.Emit(System.Reflection.Emit.OpCodes.Ret);
		return (Func<T>)read.CreateDelegate(typeof(Func<T>));
	}

	internal static float GetGravity()
	{
		if (_gravityRead == null) _gravityRead = StaticReader(typeof(NPC).GetField("gravity", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public), 0.3f);
		return _gravityRead();
	}

	internal static void SetGravity(float value)
	{
		if (_gravityWrite == null)
		{
			FieldInfo field = typeof(NPC).GetField("gravity", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);
			if (field == null) { _gravityWrite = _ => { }; return; }
			var write = new System.Reflection.Emit.DynamicMethod("write_gravity", typeof(void), new[] { typeof(float) }, typeof(NPC), true);
			var il = write.GetILGenerator();
			il.Emit(System.Reflection.Emit.OpCodes.Ldarg_0);
			il.Emit(System.Reflection.Emit.OpCodes.Stsfld, field);
			il.Emit(System.Reflection.Emit.OpCodes.Ret);
			_gravityWrite = (Action<float>)write.CreateDelegate(typeof(Action<float>));
		}
		_gravityWrite(value);
	}

	private static int StaticInt(ref Func<int> read, string name, int fallback)
	{
		if (read == null) read = StaticReader(typeof(NPC).GetField(name, BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public), fallback);
		return read();
	}

	private static bool SetAt(bool[] set, int index) => set != null && index >= 0 && index < set.Length && set[index];

	private static void FillUpdateInput(ref NativeNpcAiInput input, NPC npc)
	{
		input.Gravity = GetGravity();
		uint world = 0;
		if (Main.raining) world |= 1;
		if (Main.slimeRain) world |= 2;
		if (Main.pumpkinMoon) world |= 4;
		if (Main.snowMoon) world |= 8;
		if (SetAt(NPC.npcsFoundForCheckActive, 210) || SetAt(NPC.npcsFoundForCheckActive, 211)) world |= 16;
		if (Main.dontStarveWorld) world |= 32;
		input.WorldFlags = world;
		input.InvasionType = Main.invasionType;
		input.SWidth = NPC.sWidth; input.SHeight = NPC.sHeight;
		input.ActiveRangeX = StaticInt(ref _activeRangeXField, "activeRangeX", (int)(NPC.sWidth * 2.1));
		input.ActiveRangeY = StaticInt(ref _activeRangeYField, "activeRangeY", (int)(NPC.sHeight * 2.1));
		input.MultiplayerNpcSmoothingRange = Main.multiplayerNPCSmoothingRange;
		input.OffSetDelayTime = NPC.offSetDelayTime;
		input.TrailingMode = -1;
		if (npc == null) return;
		int type = npc.type;
		if (type >= 0 && type < NPCID.Sets.TrailingMode.Length) input.TrailingMode = NPCID.Sets.TrailingMode[type];
		uint flags = 0;
		if (SetAt(NPCID.Sets.NoMultiplayerSmoothingByType, type)) flags |= 1;
		if (SetAt(NPCID.Sets.NoMultiplayerSmoothingByAI, npc.aiStyle)) flags |= 2;
		if (SetAt(NPCID.Sets.TakesDamageFromHostilesWithoutBeingFriendly, type)) flags |= 4;
		if (SetAt(NPCID.Sets.CanBeHurtByBees, type)) flags |= 8;
		if (SetAt(Main.npcCatchable, type)) flags |= 16;
		if (SetAt(NPCID.Sets.CritterThatCanTurnOnPlayers, type)) flags |= 32;
		if (SetAt(NPCID.Sets.SkipUpdateInUnsyncedTiles, type)) flags |= 64;
		if (SetAt(NPCID.Sets.HurtingBees, type)) flags |= 128;
		input.TypeFlags = flags;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// Counters: the [NPC] update line and the census per-entry line.

	private static readonly string[] UnitNames = { "shared", "body", "buffs", "collision", "water", "despawn", "strike", "death", "contact", "spawnflow", "spawntile", "selectA", "selectB", "selectC", "selectD" };

	internal static string UpdateSummary()
	{
		long native = 0, managed = 0, failures = 0;
		List<string> units = new List<string>();
		for (int u = 0; u < UnitNames.Length; u++)
		{
			long n = 0, m = 0, f = 0;
			for (int e = u * 16; e < u * 16 + 16 && e < NpcEntry.Slots; e++) { n += _updNative[e]; m += _updManaged[e]; f += _updFailures[e]; }
			native += n; managed += m; failures += f;
			if (n > 0 || m > 0 || f > 0) units.Add(u + "-" + UnitNames[u] + ":" + n + "/" + m + "/" + f);
		}
		return "[NPC] update: native=" + native + " managed=" + managed + " failures=" + failures + (_updateOff ? " (NPC_UPDATE_OFF)" : "")
			+ " units(native/managed/failures)=" + (units.Count == 0 ? "none" : string.Join(" ", units))
			+ (_failedEntries.Count == 0 ? "" : " failedEntries=" + string.Join(",", _failedEntries))
			+ (_failedSpawnEntries.Count == 0 ? "" : " failedSpawnEntries=" + string.Join(",", _failedSpawnEntries))
			+ "\n" + WalkSummary();
	}

	internal static void ReportUpdateCensus()
	{
		List<string> perEntry = new List<string>();
		long failures = 0;
		for (int e = 0; e < NpcEntry.Slots; e++)
		{
			failures += _updFailures[e];
			if (_updNative[e] > 0 || _updManaged[e] > 0 || _updFailures[e] > 0) perEntry.Add(e + ":" + _updNative[e] + "/" + _updManaged[e] + "/" + _updFailures[e]);
		}
		Console.WriteLine("[NPC-CENSUS] update failures=" + failures + " per entry native/managed/failures: " + (perEntry.Count == 0 ? "none" : string.Join(" ", perEntry)));
	}

	internal static long UpdateNativeCalls(int entry) => entry >= 0 && entry < NpcEntry.Slots ? _updNative[entry] : 0;
	internal static long UpdateManagedCalls(int entry) => entry >= 0 && entry < NpcEntry.Slots ? _updManaged[entry] : 0;
	internal static long UpdateFailures(int entry) => entry >= 0 && entry < NpcEntry.Slots ? _updFailures[entry] : 0;

	// ---------------------------------------------------------------------------------------------------------------
	// Unit families: one partial pair per unit, implemented in NpcUnit<N><Name>.cs (ids npc_unit_id(N, n) =
	// 150000 + N * 1000 + n). Check the id range, run the id, set handled = true; an id nobody handles is a native
	// failure. The contact unit (8) gets npc == null.

	static partial void PresentationUnit1(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit2(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit3(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit4(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit5(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit6(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit7(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void PresentationUnit8(NPC npc, ref NativeNpcCommand c, ref bool handled);
	static partial void ServiceUnit1(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit2(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit3(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit4(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit5(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit6(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit7(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);
	static partial void ServiceUnit8(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled);

	private static void PresentationUnits(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] < 151000 || c.Ints[0] > 158999) return;
		if (!handled) PresentationUnit1(npc, ref c, ref handled);
		if (!handled) PresentationUnit2(npc, ref c, ref handled);
		if (!handled) PresentationUnit3(npc, ref c, ref handled);
		if (!handled) PresentationUnit4(npc, ref c, ref handled);
		if (!handled) PresentationUnit5(npc, ref c, ref handled);
		if (!handled) PresentationUnit6(npc, ref c, ref handled);
		if (!handled) PresentationUnit7(npc, ref c, ref handled);
		if (!handled) PresentationUnit8(npc, ref c, ref handled);
	}

	private static void ServiceUnits(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] < 151000 || c.Ints[0] > 158999) return;
		if (!handled) ServiceUnit1(npc, ref c, ref result, ref handled);
		if (!handled) ServiceUnit2(npc, ref c, ref result, ref handled);
		if (!handled) ServiceUnit3(npc, ref c, ref result, ref handled);
		if (!handled) ServiceUnit4(npc, ref c, ref result, ref handled);
		if (!handled) ServiceUnit5(npc, ref c, ref result, ref handled);
		if (!handled) ServiceUnit6(npc, ref c, ref result, ref handled);
		if (!handled) ServiceUnit7(npc, ref c, ref result, ref handled);
		if (!handled) ServiceUnit8(npc, ref c, ref result, ref handled);
	}
}
