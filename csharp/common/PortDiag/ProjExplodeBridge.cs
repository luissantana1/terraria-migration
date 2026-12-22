using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent.Achievements;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10b-9f part 1: a projectile's blast on tiles and walls runs natively (`terraria_rs` `proj_explode`): `Projectile.Kill_ExplodeTiles`,
// `ExplodeTiles`, `ShouldWallExplode`, `CanExplodeTile` and `ExplodeCrackedTiles`. The decisions and the blast geometry are native; the tile
// reads, the tile sets, `Main.rand` and the world writes (`WorldGen.KillTile`, `KillWall`, `PlaceTile`, `SlopeTile`, `Convert`,
// `NetMessage.SendData(17, ...)`, `Item.RequestNewItem`, the 736-738 sound and dust, `AchievementsHelper.CurrentlyMining`) are managed calls
// made in place through the host callback (`Op`). The rewriter mode `proj-explode-native` makes the first statement of each method a call
// here under `Live`; with RUST_LIVE off, or when the library or the layout check fails, the managed bodies run unchanged.
// A managed exception inside an op (vanilla would throw at that read) turns every later op of the call into a no-op and is rethrown once the
// native call returns, so nothing after the throwing read takes effect.
[StructLayout(LayoutKind.Sequential)]
internal struct ProjExplodeCtx
{
	public int Type, AiStyle;
	public uint Flags;
	public int NetMode, Damage, Width, Height, MaxTilesX, MaxTilesY, UnderworldLayer;
	public float PosX, PosY, VelX, VelY, CenterX, CenterY, Ai0, Ai1, Ai2;
}

internal static unsafe class ProjExplodeBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, int c, int d);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_explode_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_kill_explode_tiles(ProjExplodeCtx* ctx, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_explode_tiles(ProjExplodeCtx* ctx, float cx, float cy, int radius, int minI, int maxI, int minJ, int maxJ, int wallSplode, int hardOres, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_explode_cracked_tiles(ProjExplodeCtx* ctx, float cx, float cy, int radius, int minI, int maxI, int minJ, int maxJ, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_should_wall_explode(ProjExplodeCtx* ctx, float cx, float cy, int radius, int minI, int maxI, int minJ, int maxJ, IntPtr host, int* result);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_can_explode_tile(ProjExplodeCtx* ctx, int x, int y, int hardOres, IntPtr host, int* result);

	// proj_explode::flag
	private const uint F_MINE = 1, F_NO_DROP = 2, F_GOOD_WORLD = 4, F_TENTH = 8, F_REMIX = 16, F_HARD_MODE = 32, F_DOWNED_GOLEM = 64;

	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static HostOp _op; // kept alive for the native side
	private static IntPtr _opPtr;
	internal static long Calls;

	private static Projectile _proj;
	// The result slot of the two bool entries (written by the native side as the call ends, after any nested call).
	private static readonly int* _result = (int*)Marshal.AllocHGlobal(sizeof(int));
	private static Exception _pending;

	/// True when the blast methods run natively: RUST_LIVE=1, the library loads and the layout agrees.
	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int size = trs_proj_explode_layout();
				if (size != Marshal.SizeOf<ProjExplodeCtx>()) { Console.WriteLine("[PROJ-EXPLODE] layout mismatch (native " + size + ", managed " + Marshal.SizeOf<ProjExplodeCtx>() + "); the blasts stay managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[PROJ-EXPLODE] Projectile.Kill_ExplodeTiles, ExplodeTiles, ShouldWallExplode, CanExplodeTile and ExplodeCrackedTiles run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[PROJ-EXPLODE] native blasts unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static int Op(int op, int a, int b, int c, int d)
	{
		if (_pending != null) return -1; // vanilla stopped at the throwing read
		try
		{
			return Op2(op, a, b, c, d);
		}
		catch (Exception e)
		{
			_pending = e;
			return -1;
		}
	}

	private static int Op2(int op, int a, int b, int c, int d)
	{
		switch (op)
		{
		case 1: return Main.rand.Next(a);
		case 10:
		{
			Tile t = Main.tile[a, b];
			if (t == null) return -1;
			return t.type | (t.active() ? 1 << 16 : 0) | (t.nactive() ? 1 << 17 : 0) | (t.halfBrick() ? 1 << 18 : 0) | (t.slope() & 7) << 19;
		}
		case 11: { Tile t = Main.tile[a, b]; return t == null ? -1 : t.wall; }
		case 14:
		{
			Tile t = Main.tile[a, b]; // vanilla's unchecked read: a null entry throws here
			return t.type | (t.active() ? 1 << 16 : 0) | (t.nactive() ? 1 << 17 : 0) | (t.halfBrick() ? 1 << 18 : 0) | (t.slope() & 7) << 19;
		}
		case 15: return Main.tile[a, b].wall;
		case 12: return Main.tile[a, b].frameY;
		case 13: return (Main.tileDungeon[a] || TileID.Sets.BasicChest[a] ? 1 : 0) | (TileID.Sets.CrackedBricks[a] ? 2 : 0);
		case 20: WorldGen.KillTile(a, b); return 0;
		case 21: WorldGen.KillWall(a, b); return 0;
		case 22: NetMessage.SendData(17, -1, -1, null, a, b, c, d); return 0;
		case 23: return WorldGen.PlaceTile(a, b, c, mute: false, forced: true) ? 1 : 0;
		case 24: WorldGen.SlopeTile(a, b); return 0;
		case 25: return WorldGen.BlockBelowMakesSandFall(a, b) ? 1 : 0;
		case 26: return WorldGen.SolidTile3(a, b) ? 1 : 0;
		case 27:
		{
			int n = Player.FindClosest(_proj.position, _proj.width, _proj.height);
			return (double)(_proj.Center - Main.player[n].Center).Length() > (double)Main.MaxWorldViewSize.X * 0.75 ? 1 : 0;
		}
		case 28:
		{
			Vector2 at = (c & 1) != 0 ? _proj.Center + new Vector2(0f, -2f) : _proj.Center;
			NewItemOwnership own = (c & 2) != 0 ? NewItemOwnership.ReserveForLocalPlayer : NewItemOwnership.None;
			if ((c & 4) != 0) Item.RequestNewItem(_proj.GetItemSource_DropAsItem(), at, a, b, 0, own, Vector2.Zero);
			else Item.RequestNewItem(_proj.GetItemSource_DropAsItem(), at, a, b, 0, own);
			return 0;
		}
		case 29: WorldGen.Convert(a, b, c, 4); return 0;
		case 30: AchievementsHelper.CurrentlyMining = a != 0; return 0;
		case 31: SoundEngine.PlaySound(SoundID.Item127, _proj.position); return 0;
		case 32: Dust.NewDust(_proj.position, 16, 16, a); return 0;
		default: return 0;
		}
	}

	private static ProjExplodeCtx Pack(Projectile p)
	{
		uint f = 0;
		if (p.owner == Main.myPlayer) f |= F_MINE;
		if (p.noDropItem) f |= F_NO_DROP;
		if (Main.getGoodWorld) f |= F_GOOD_WORLD;
		if (Main.tenthAnniversaryWorld) f |= F_TENTH;
		if (Main.remixWorld) f |= F_REMIX;
		if (Main.hardMode) f |= F_HARD_MODE;
		if (NPC.downedGolemBoss) f |= F_DOWNED_GOLEM;
		Vector2 center = p.Center;
		return new ProjExplodeCtx
		{
			Type = p.type, AiStyle = p.aiStyle, Flags = f, NetMode = Main.netMode, Damage = p.damage, Width = p.width, Height = p.height,
			MaxTilesX = Main.maxTilesX, MaxTilesY = Main.maxTilesY, UnderworldLayer = Main.UnderworldLayer,
			PosX = p.position.X, PosY = p.position.Y, VelX = p.velocity.X, VelY = p.velocity.Y, CenterX = center.X, CenterY = center.Y,
			Ai0 = p.ai[0], Ai1 = p.ai[1], Ai2 = p.ai[2],
		};
	}

	private delegate int Call(ProjExplodeCtx* ctx);

	// One native call with this call's state; restores the outer state, rethrows a host exception. False (the managed body runs) only when
	// the native side refused the call before it began.
	private static bool Run(Projectile p, Call call)
	{
		ProjExplodeCtx c = Pack(p);
		Projectile sp = _proj; Exception se = _pending;
		_proj = p; _pending = null;
		int status;
		Exception pending;
		try
		{
			status = call(&c);
			pending = _pending;
		}
		finally
		{
			_proj = sp; _pending = se;
		}
		Calls++;
		if (pending != null) throw new InvalidOperationException("native projectile blast: a managed call threw", pending);
		if (status == 1) { Console.WriteLine("[PROJ-EXPLODE] native call refused; managed body runs"); return false; }
		if (status != 0) { Console.WriteLine("[PROJ-EXPLODE] native call failed (status " + status + "); stays managed from now on"); _ready = 0; }
		return true;
	}

	public static bool KillExplodeTiles(Projectile p) => Run(p, c => trs_proj_kill_explode_tiles(c, _opPtr));

	public static bool ExplodeTiles(Projectile p, Vector2 spot, int radius, int minI, int maxI, int minJ, int maxJ, bool wallSplode, bool hardOres) =>
		Run(p, c => trs_proj_explode_tiles(c, spot.X, spot.Y, radius, minI, maxI, minJ, maxJ, wallSplode ? 1 : 0, hardOres ? 1 : 0, _opPtr));

	public static bool ExplodeCrackedTiles(Projectile p, Vector2 spot, int radius, int minI, int maxI, int minJ, int maxJ) =>
		Run(p, c => trs_proj_explode_cracked_tiles(c, spot.X, spot.Y, radius, minI, maxI, minJ, maxJ, _opPtr));

	public static bool TryShouldWallExplode(Projectile p, Vector2 spot, int radius, int minI, int maxI, int minJ, int maxJ, out bool result)
	{
		*_result = 0;
		bool ran = Run(p, c => trs_proj_should_wall_explode(c, spot.X, spot.Y, radius, minI, maxI, minJ, maxJ, _opPtr, _result));
		result = *_result != 0;
		return ran;
	}

	public static bool TryCanExplodeTile(Projectile p, int x, int y, bool hardOres, out bool result)
	{
		*_result = 0;
		bool ran = Run(p, c => trs_proj_can_explode_tile(c, x, y, hardOres ? 1 : 0, _opPtr, _result));
		result = *_result != 0;
		return ran;
	}
}
