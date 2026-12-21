using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.GameContent.Events;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10b-7: `CoinLossRevengeSystem` natively (`terraria_rs` `sim/revenge.rs`) when RUST_LIVE=1. The rewriter mode
// `revenge-native` makes the public methods of `CoinLossRevengeSystem` (CacheEnemy, Reset, Update, CheckRespawns,
// AddMarkerFromReader, DestroyMarker, SendAllMarkersToPlayer) call this bridge first; the native store then owns the markers and
// the managed `_markers` list stays empty. The host operations: the NPC's invasion group, the despawn discouragement and the spawn
// (both on a managed `RevengeMarker` built from the native fields, with its id, so the counter does not move), the network sends.
[StructLayout(LayoutKind.Sequential)]
internal struct NativeRevengeMarker
{
	public float LocationX, LocationY, NpcHpPercent, BaseValue;
	public int NpcNetId, NpcType, NpcAiStyle, CoinsValue, ExpirationTime, UniqueId, SpawnedFromStatue, ForceExpire, AttemptedRespawn;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeRevengeWorld
{
	public float LeftWorld, RightWorld, TopWorld, BottomWorld;
	public int NetMode, DedServ, InvasionType, Dd2Ongoing, PumpkinMoon, SnowMoon, Eclipse, DayTime;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeRevengeNpc
{
	public float PositionX, PositionY, CenterX, CenterY, LifePercent, Value;
	public int Width, Height, Boss, RealLife, WhoAmI, Rarity, ExtraValue, NetId, NpcType, AiStyle, SpawnedFromStatue;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeRevengePlayer
{
	public int Index;
	public float CenterX, CenterY;
}

internal static unsafe class RevengeBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, NativeRevengeMarker* marker);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_revenge_layout(int* sizes);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_revenge_reset();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_revenge_update(NativeRevengeWorld* world, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_revenge_cache_enemy(NativeRevengeNpc* npc, NativeRevengeWorld* world, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_revenge_check_respawns(NativeRevengePlayer* players, int count, NativeRevengeWorld* world, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_revenge_add_from_net(NativeRevengeMarker* marker);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_revenge_destroy(int uniqueId);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_revenge_count();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_revenge_get(int index, NativeRevengeMarker* marker);

	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	private static Exception _pending;

	/// True when the native store owns the markers (RUST_LIVE=1 and the layouts agree).
	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int* s = stackalloc int[4];
				trs_revenge_layout(s);
				if (s[0] != Marshal.SizeOf<NativeRevengeMarker>() || s[1] != Marshal.SizeOf<NativeRevengeWorld>() || s[2] != Marshal.SizeOf<NativeRevengeNpc>() || s[3] != Marshal.SizeOf<NativeRevengePlayer>())
				{
					Console.WriteLine("[REVENGE] layout mismatch; the revenge system stays managed");
					return false;
				}
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[REVENGE] the coin-loss revenge system runs natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[REVENGE] native revenge system unavailable, stays managed: " + e.Message);
				return false;
			}
		}
	}

	private static int B(bool v) => v ? 1 : 0;

	private static NativeRevengeWorld World() => new NativeRevengeWorld
	{
		LeftWorld = Main.leftWorld, RightWorld = Main.rightWorld, TopWorld = Main.topWorld, BottomWorld = Main.bottomWorld,
		NetMode = Main.netMode, DedServ = B(Main.dedServ), InvasionType = Main.invasionType, Dd2Ongoing = B(DD2Event.Ongoing),
		PumpkinMoon = B(Main.pumpkinMoon), SnowMoon = B(Main.snowMoon), Eclipse = B(Main.eclipse), DayTime = B(Main.dayTime),
	};

	/// A managed marker with the native fields and id (the id counter does not move): for the spawn, the discouragement test and
	/// the sends, which read only these fields.
	private static CoinLossRevengeSystem.RevengeMarker Managed(NativeRevengeMarker* m) =>
		new CoinLossRevengeSystem.RevengeMarker(new Vector2(m->LocationX, m->LocationY), m->NpcNetId, m->NpcHpPercent, m->NpcType, m->NpcAiStyle,
			m->CoinsValue, m->BaseValue, m->SpawnedFromStatue != 0, 0, m->UniqueId);

	private static int Op(int op, int a, NativeRevengeMarker* m)
	{
		if (_pending != null) return 0;
		try
		{
			switch (op)
			{
				case 1: return NPC.GetNPCInvasionGroup(a);
				case 2: return B(Managed(m).WouldNPCBeDiscouraged(Main.player[a]));
				case 3: Managed(m).SpawnEnemy(); return 0;
				case 4: NetMessage.SendData(127, -1, -1, null, a); return 0;
				case 5: NetMessage.SendCoinLossRevengeMarker(Managed(m), a); return 0;
			}
			return 0;
		}
		catch (Exception e) { _pending = e; return 0; }
	}

	private static void Done(int status, string what)
	{
		Exception e = _pending;
		_pending = null;
		if (e != null) throw new InvalidOperationException("native revenge " + what + ": a host operation threw", e);
		if (status != 0) Console.WriteLine("[REVENGE] native " + what + " failed (status " + status + ")");
	}

	public static void CacheEnemy(NPC npc)
	{
		int num = npc.netID;
		if (NPCID.Sets.RespawnEnemyID.TryGetValue(num, out var value)) num = value;
		NativeRevengeNpc n = new NativeRevengeNpc
		{
			PositionX = npc.position.X, PositionY = npc.position.Y, CenterX = npc.Center.X, CenterY = npc.Center.Y, LifePercent = npc.GetLifePercent(), Value = npc.value,
			Width = npc.width, Height = npc.height, Boss = B(npc.boss), RealLife = npc.realLife, WhoAmI = npc.whoAmI, Rarity = npc.rarity, ExtraValue = npc.extraValue,
			NetId = num, NpcType = npc.type, AiStyle = npc.aiStyle, SpawnedFromStatue = B(npc.SpawnedFromStatue),
		};
		NativeRevengeWorld w = World();
		Done(trs_revenge_cache_enemy(&n, &w, _opPtr), "CacheEnemy");
	}

	public static void Reset() => Done(trs_revenge_reset(), "Reset");

	public static void Update()
	{
		NativeRevengeWorld w = World();
		Done(trs_revenge_update(&w, _opPtr), "Update");
	}

	public static void CheckRespawns()
	{
		var list = new List<NativeRevengePlayer>();
		for (int i = 0; i < 255; i++)
		{
			Player p = Main.player[i];
			if (p.active && !p.dead) list.Add(new NativeRevengePlayer { Index = i, CenterX = p.Center.X, CenterY = p.Center.Y });
		}
		NativeRevengePlayer[] arr = list.ToArray();
		NativeRevengeWorld w = World();
		fixed (NativeRevengePlayer* ps = arr) Done(trs_revenge_check_respawns(ps, arr.Length, &w, _opPtr), "CheckRespawns");
	}

	public static void AddFromReader(BinaryReader reader)
	{
		NativeRevengeMarker m = default;
		m.UniqueId = reader.ReadInt32();
		Vector2 at = reader.ReadVector2(); m.LocationX = at.X; m.LocationY = at.Y;
		m.NpcNetId = reader.ReadInt32(); m.NpcHpPercent = reader.ReadSingle(); m.NpcType = reader.ReadInt32(); m.NpcAiStyle = reader.ReadInt32();
		m.CoinsValue = reader.ReadInt32(); m.BaseValue = reader.ReadSingle(); m.SpawnedFromStatue = B(reader.ReadBoolean());
		Done(trs_revenge_add_from_net(&m), "AddMarkerFromReader");
	}

	public static void Destroy(int uniqueId) => Done(trs_revenge_destroy(uniqueId), "DestroyMarker");

	public static void SendAllToPlayer(int plr)
	{
		foreach (NativeRevengeMarker m in Markers()) { NativeRevengeMarker c = m; NetMessage.SendCoinLossRevengeMarker(Managed(&c), plr); }
	}

	public static int Count => trs_revenge_count();

	/// The markers in list order (the snapshot's v58 list and the sends).
	public static List<NativeRevengeMarker> Markers()
	{
		var rows = new List<NativeRevengeMarker>();
		int n = trs_revenge_count();
		for (int i = 0; i < n; i++) { NativeRevengeMarker m; if (trs_revenge_get(i, &m) == 0) rows.Add(m); }
		return rows;
	}
}
