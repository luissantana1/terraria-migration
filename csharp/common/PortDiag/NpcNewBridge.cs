using System;
using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Chat;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.ID;
using Terraria.Localization;

namespace Terraria.PortDiag;

// Plan 72, 10b-9g1: `NPC.NewNPC` (with `GetAvailableNPCSlot`, `IsSpawnSlotInUse`, `GiveTownUniqueDataToNPCsThatNeedIt`) and `NPC.ReleaseNPC` run
// natively (`terraria_rs` `npc_new`). The decisions are native; the slot reads and every write (`NewNPCInstanceInSlot`, `SetDefaults`, the town
// name and variation, `Bottom`, `WetCollision`, the fields, the boss announcement, `OnSpawn`, `TargetClosest`, `SendData(71)`) are managed calls
// made in place through the host callback (`Op`). The entity source stays here (`_source`, saved and restored around each native call since
// `OnSpawn` can spawn again). The rewriter mode `npc-new-native` makes the first statement of both methods a call here under `Live`; with
// RUST_LIVE off, or when the library or the layout check fails, the managed bodies run unchanged. A managed exception inside an op turns the
// later ops into no-ops and is rethrown once the native call returns.
[StructLayout(LayoutKind.Sequential)]
internal struct NpcNewCtx
{
	public uint Flags;
	public int NetMode, MaxNpcs, MyPlayer, NpcCount, ActiveTime;
}

internal static unsafe class NpcNewBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, int c, int d);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_npc_new_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_npc_new(NpcNewCtx* ctx, int x, int y, int ty, int start, float ai0, float ai1, float ai2, float ai3, int target, IntPtr host, int* result);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_npc_release(NpcNewCtx* ctx, int x, int y, int ty, int style, int who, IntPtr host, int* result);

	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	internal static long CallsNew, CallsRelease;
	private static IEntitySource _source;
	private static Exception _pending;
	private static readonly int* _result = (int*)Marshal.AllocHGlobal(sizeof(int));
	private static FieldInfo _needsUnique, _activeTime;

	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int size = trs_npc_new_layout();
				if (size != Marshal.SizeOf<NpcNewCtx>()) { Console.WriteLine("[NPC-NEW] layout mismatch (native " + size + ", managed " + Marshal.SizeOf<NpcNewCtx>() + "); NewNPC stays managed"); return false; }
				_needsUnique = typeof(NPC).GetField("needsUniqueInfoUpdate", BindingFlags.Instance | BindingFlags.NonPublic);
				_activeTime = typeof(NPC).GetField("activeTime", BindingFlags.Static | BindingFlags.NonPublic);
				if (_needsUnique == null || _activeTime == null) { Console.WriteLine("[NPC-NEW] NPC fields not found; NewNPC stays managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[NPC-NEW] NPC.NewNPC and NPC.ReleaseNPC run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[NPC-NEW] native NewNPC unavailable, stays managed: " + e.Message);
				return false;
			}
		}
	}

	private static int Op(int op, int a, int b, int c, int d)
	{
		if (_pending != null) return 0;
		try
		{
			return Op2(op, a, b, c, d);
		}
		catch (Exception e)
		{
			_pending = e;
			return 0;
		}
	}

	private static int Op2(int op, int a, int b, int c, int d)
	{
		switch (op)
		{
		case 1: return Main.rand.Next(a);
		case 10: return NPCID.FromNetId(a);
		case 11: return (NPCID.Sets.SearchSpawnSlotsInReverse[a] ? 1 : 0) | (NPCID.Sets.CannotSpawnInSlot0[a] ? 2 : 0);
		case 12: return Main.npc[a].active ? 1 : 0;
		case 13: return NPC.spawnSlotProtected[a];
		case 14: return Main.npc[a].CanBeReplacedByOtherNPCs ? 1 : 0;
		case 20: NPC.spawnSlotProtected[a] = 2; NPC.NewNPCInstanceInSlot(a, 0); return 0;
		case 21: Main.npc[a].SetDefaults(b); return 0;
		case 22: return Main.npc[a].isLikeATownNPC ? 1 : 0;
		case 23: Main.npc[a].GivenName = NPC.getNewNPCName(b); return 0;
		case 24:
		{
			if (!TownNPCProfiles.Instance.GetProfile(b, out ITownNPCProfile profile)) return 0;
			NPC n = Main.npc[a];
			n.townNpcVariationIndex = profile.RollVariation();
			n.GivenName = profile.GetNameForVariant(n);
			return 1;
		}
		case 25: return NPC.ShimmeredTownNPCs[a] ? 1 : 0;
		case 26: Main.npc[a].townNpcVariationIndex = b; return 0;
		case 27: _needsUnique.SetValue(Main.npc[a], true); return 0;
		case 28: Main.npc[a].Bottom = new Vector2(b, c); return 0;
		case 29: Main.npc[a].active = true; return 0;
		case 30: Main.npc[a].timeLeft = b; return 0;
		case 31: return Main.npc[a].noTileCollide ? 1 : 0;
		case 32: { NPC n = Main.npc[a]; n.wet = Collision.WetCollision(n.position, n.width, n.height); return 0; }
		case 33: Main.npc[a].ai[b] = *(float*)&c; return 0;
		case 34: Main.npc[a].target = b; Main.npc[a].targetSetFrame = Main.EverLastingTicker; return 0;
		case 35: Main.npc[a].spawnNeedsSyncing = true; return 0;
		case 36: ChatHelper.BroadcastChatMessage(NetworkText.FromKey("Announcement.HasAwoken", Main.npc[a].GetTypeNetName()), ChatColors.BossOrEvent); return 0;
		case 37: Main.npc[a].OnSpawn(_source); return 0;
		case 40: NetMessage.SendData(71, -1, -1, null, a, b, c, d); return 0;
		case 41: return Main.npcCatchable[a] ? 1 : 0;
		case 42: return NPC.CanReleaseNPCs(a) ? 1 : 0;
		case 43: _source = NPC.GetSpawnSource_NPCRelease(a); return 0;
		case 44: Main.npc[a].releaseOwner = (short)b; return 0;
		case 45: Main.npc[a].TargetClosest(); return 0;
		case 46: Main.npc[a].netUpdate = true; return 0;
		case 47: return Main.player[a].direction;
		case 48: Main.npc[a].SpawnedFromStatue = true; Main.npc[a].CanBeReplacedByOtherNPCs = true; return 0;
		case 49: Main.npc[a].direction = b; Main.npc[a].spriteDirection = b; return 0;
		default: return 0;
		}
	}

	private static NpcNewCtx Pack() => new NpcNewCtx
	{
		Flags = Main.getGoodWorld ? 1u : 0u, NetMode = Main.netMode, MaxNpcs = Main.maxNPCs, MyPlayer = Main.myPlayer, NpcCount = NPCID.Count,
		ActiveTime = (int)_activeTime.GetValue(null),
	};

	private delegate int Call(NpcNewCtx* ctx);

	private static bool Run(IEntitySource source, Call call, out int result)
	{
		NpcNewCtx c = Pack();
		IEntitySource ss = _source; Exception se = _pending;
		_source = source; _pending = null;
		int status;
		Exception pending;
		try
		{
			*_result = 0;
			status = call(&c);
			result = *_result;
			pending = _pending;
		}
		finally
		{
			_source = ss; _pending = se;
		}
		if (pending != null) throw new InvalidOperationException("native NewNPC/ReleaseNPC: a managed call threw", pending);
		if (status == 1) { Console.WriteLine("[NPC-NEW] native call refused; managed body runs"); return false; }
		if (status != 0) { Console.WriteLine("[NPC-NEW] native call failed (status " + status + "); stays managed from now on"); _ready = 0; }
		return true;
	}

	public static bool TryNewNPC(IEntitySource source, int x, int y, int type, int start, float ai0, float ai1, float ai2, float ai3, int target, out int result)
	{
		CallsNew++;
		return Run(source, c => trs_npc_new(c, x, y, type, start, ai0, ai1, ai2, ai3, target, _opPtr, _result), out result);
	}

	public static bool TryReleaseNPC(int x, int y, int type, int style, int who, out int result)
	{
		CallsRelease++;
		return Run(null, c => trs_npc_release(c, x, y, type, style, who, _opPtr, _result), out result);
	}
}
