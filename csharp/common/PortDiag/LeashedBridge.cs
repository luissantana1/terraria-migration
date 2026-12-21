using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Tile_Entities;
using Terraria.ID;
using Terraria.Net;

namespace Terraria.PortDiag;

// Plan 72, 10b-6: the leashed entities (kites and critters tied to an anchor tile entity) run natively (`terraria_rs`
// `sim/leashed.rs`, `leashed_critter.rs`, `leashed_kite.rs`) on the linked dedicated host with RUST_LIVE=1. The rewriter mode
// `leashed-native` makes `LeashedEntity.UpdateEntities/Clear`, the section list's `Activate/Sync` and the anchor's
// `RespawnLeashedEntity/DespawnLeashedEntity` call this bridge first. The native store then owns the entities, their sections and
// the active-section list; the managed lists stay empty. Everything that belongs to another system is one host operation (`Op`):
// `Main.rand` (so vanilla's single stream and its order hold), the tile queries, the dummy NPC and dummy projectile, the
// section clock and the net sends. A host exception is kept and rethrown after the native call.
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct LeashedRecord
{
	public fixed double D[4];
	public double WorldSurface;
	public float WindForVisuals, CloudAlpha;
	public uint GameUpdateCount;
	public int NetMode, MaxTilesX, MaxTilesY, RemixWorld, BLen;
	public fixed int I[16];
	public fixed float F[32];
	public fixed byte Bytes[192];
}

internal static unsafe class LeashedBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, LeashedRecord* r);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_leashed_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern long trs_leashed_classes();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_leashed_update(LeashedRecord* r, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_leashed_clear(int keep, LeashedRecord* r, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_leashed_section_activated(int x, int y, LeashedRecord* r, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_leashed_section_sync(int x, int y, int toClient, LeashedRecord* r, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_leashed_respawn(int x, int y, int isKite, int itemType, LeashedRecord* r, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_leashed_despawn(int x, int y);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_leashed_count();

	private const int LastKind = 21;

	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static HostOp _op;
	private static IntPtr _opPtr;
	private static Exception _pending;
	private static NPC _npcDummy;
	private static long _updates;

	/// True when the native store owns the leashed entities: RUST_LIVE=1, a dedicated server (the linked host), the layouts agree
	/// and every class is ported. In any other net mode the managed classes run unchanged.
	public static bool Live
	{
		get
		{
			if (Main.netMode != 2) return false;
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int size = trs_leashed_layout();
				if (size != Marshal.SizeOf<LeashedRecord>()) { Console.WriteLine("[LEASHED] layout mismatch (native " + size + ", managed " + Marshal.SizeOf<LeashedRecord>() + "); the leashed entities stay managed"); return false; }
				long mask = trs_leashed_classes();
				long all = 0;
				for (int k = 1; k <= LastKind; k++) all |= 1L << k;
				if ((mask & all) != all) return false; // classes not ported yet: stay managed, quietly
				_npcDummy = new NPC();
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[LEASHED] the leashed entities (kites, critters) run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[LEASHED] native leashed entities unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static void Pack(LeashedRecord* r)
	{
		*r = default;
		r->WorldSurface = Main.worldSurface;
		r->WindForVisuals = Main.WindForVisuals;
		r->CloudAlpha = Main.cloudAlpha;
		r->GameUpdateCount = Main.GameUpdateCount;
		r->NetMode = Main.netMode;
		r->MaxTilesX = Main.maxTilesX;
		r->MaxTilesY = Main.maxTilesY;
		r->RemixWorld = Main.remixWorld ? 1 : 0;
	}

	private static void Done(int status, string what)
	{
		Exception e = _pending;
		_pending = null;
		if (e != null) throw new InvalidOperationException("native leashed entities " + what + ": a host operation threw", e);
		if (status != 0) Console.WriteLine("[LEASHED] native " + what + " failed (status " + status + ")");
	}

	public static void UpdateEntities()
	{
		LeashedRecord r; Pack(&r);
		_pending = null;
		Done(trs_leashed_update(&r, _opPtr), "UpdateEntities");
		_updates++;
	}

	public static void Clear(bool keepActiveSections)
	{
		LeashedRecord r; Pack(&r);
		_pending = null;
		Done(trs_leashed_clear(keepActiveSections ? 1 : 0, &r, _opPtr), "Clear");
	}

	public static void SectionActivated(Point coordinates)
	{
		LeashedRecord r; Pack(&r);
		_pending = null;
		Done(trs_leashed_section_activated(coordinates.X, coordinates.Y, &r, _opPtr), "Activate");
	}

	public static void SectionSync(Point coordinates, int toClient)
	{
		LeashedRecord r; Pack(&r);
		_pending = null;
		Done(trs_leashed_section_sync(coordinates.X, coordinates.Y, toClient, &r, _opPtr), "Sync");
	}

	/// `TELeashedEntityAnchor.RespawnLeashedEntity` (the anchor's item type through the rewriter's accessor).
	public static void Respawn(TELeashedEntityAnchor anchor)
	{
		int item = anchor is TELeashedEntityAnchorWithItem w ? w.__BridgeItemType : 0;
		LeashedRecord r; Pack(&r);
		_pending = null;
		Done(trs_leashed_respawn(anchor.Position.X, anchor.Position.Y, anchor is TEKiteAnchor ? 1 : 0, item, &r, _opPtr), "Respawn");
	}

	/// `TELeashedEntityAnchor.DespawnLeashedEntity`.
	public static void Despawn(TELeashedEntityAnchor anchor) => trs_leashed_despawn(anchor.Position.X, anchor.Position.Y);

	/// The live entity count (diagnostics).
	public static int Count() => trs_leashed_count();

	private static int B(bool v) => v ? 1 : 0;

	private static int Op(int op, int a, int b, LeashedRecord* r)
	{
		if (_pending != null) return 0;
		try
		{
			switch (op)
			{
			case 1: return Main.rand.Next(a);
			case 2: return Main.rand.Next(a, b);
			case 3: return Main.rand.Next();
			case 4: r->F[0] = Main.rand.NextFloat(); return 0;
			case 5: return B(ActiveSections.IsSectionActive(new Point(a, b)));
			case 6:
			{
				NetPacket packet = Packet(r);
				Point section = new Point(a, b);
				NetManager.Instance.Broadcast(packet, (int i) => Netplay.Clients[i].IsSectionActive(section));
				return 0;
			}
			case 7: NetManager.Instance.SendToClient(Packet(r), a); return 0;
			case 8: NetManager.Instance.Broadcast(Packet(r)); return 0;
			case 10:
			{
				LeashedEntity proto = TECritterAnchor.GetLeashedCritterPrototype(a);
				Item sample = ContentSamples.ItemsByType[a];
				r->I[0] = proto.Type; r->I[1] = sample.makeNPC; r->I[2] = sample.placeStyle;
				return 0;
			}
			case 11:
				_npcDummy.SetDefaults(a);
				r->I[0] = _npcDummy.width; r->I[1] = _npcDummy.height; r->I[2] = _npcDummy.oldPos != null ? _npcDummy.oldPos.Length : 0;
				return 0;
			case 12: FindFrame(r); return 0;
			case 20: return B(WorldGen.SolidTileAllowPlatformTopFrame(a, b));
			case 21: return B(WorldGen.SolidTileNoPlatforms(a, b));
			case 22: return B(WorldGen.SolidTileAllowTopSlope(a, b));
			case 23: return B(WorldGen.SolidTileAllowBottomSlope(a, b));
			case 24: return B(WorldGen.AnyLiquidAt(a, b, r->I[0]));
			case 25:
			{
				Tile t = Framing.GetTileSafely(a, b);
				r->I[0] = t.liquid; r->I[1] = t.liquidType(); r->I[2] = B(t.nactive());
				r->I[3] = B(Main.tileSolid[t.type]); r->I[4] = B(Main.tileSolidTop[t.type]);
				return 0;
			}
			case 26: return B(WorldGen.InAPlaceWithWind(new Vector2(r->F[0], r->F[1]), r->I[0], r->I[1]));
			default: return LeashedBridgeKite.Op(op, a, b, r);
			}
		}
		catch (Exception e) { _pending = e; return 0; }
	}

	private static NetPacket Packet(LeashedRecord* r)
	{
		NetPacket packet = new NetPacket(NetManager.Instance.GetId<LeashedEntity.NetModule>(), 65530);
		for (int i = 0; i < r->BLen; i++) packet.Writer.Write(r->Bytes[i]);
		return packet;
	}

	/// `LeashedCritter.CopyToDummy` (the fields the native side computed), `_dummy.FindFrame()`, `CopyFromDummy`.
	private static void FindFrame(LeashedRecord* r)
	{
		NPC d = _npcDummy;
		d.type = r->I[0];
		d.width = r->I[1]; d.height = r->I[2];
		d.frame = new Rectangle(r->I[3], r->I[4], r->I[5], r->I[6]);
		d.frameCounter = r->D[0];
		d.position = new Vector2(r->F[0], r->F[1]);
		d.velocity = new Vector2(r->F[2], r->F[3]);
		d.direction = r->I[7];
		d.spriteDirection = r->I[8];
		d.scale = r->F[4];
		d.rotation = r->F[5];
		d.alpha = 0;
		d.wet = r->I[9] != 0;
		Array.Clear(d.ai, 0, d.ai.Length);
		Array.Clear(d.localAI, 0, d.localAI.Length);
		if (r->I[10] != 0) d.ai[2] = r->F[6];
		if (r->I[11] != 0) d.localAI[2] = r->F[7];
		if (r->I[12] != 0) d.Opacity = r->F[8];
		d.FindFrame();
		r->I[3] = d.frame.X; r->I[4] = d.frame.Y; r->I[5] = d.frame.Width; r->I[6] = d.frame.Height;
		r->D[0] = d.frameCounter;
		r->I[8] = d.spriteDirection;
	}
}
