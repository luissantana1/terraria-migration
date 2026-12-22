using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Plan 72, 10b-9f part 2: a projectile's visual bursts run natively (`terraria_rs` `proj_burst`): `Projectile.AI_147_Explosion` (the
// Celebration Mk2 rockets), `CreateGroundExplosion` and `DoRainbowCrystalStaffExplosion`. The decisions, the vector and color math and every
// `Main.rand` draw are native; `Dust.NewDust`, `Dust.CloneDust`, `Gore.NewGore`, the field reads and writes on `Main.dust[i]` and `Main.gore[i]`,
// `Framing.GetTileSafely`, the tile sets, `KillTile_GetTileDustAmount` and `KillTile_MakeTileDust` are managed calls made in place through the
// host callback (`Op`). The rewriter mode `proj-burst-native` makes the first statement of each method a call here under `Live`; with
// RUST_LIVE off, or when the library or the layout check fails, the managed bodies run unchanged. A managed exception inside an op turns the
// later ops of the call into no-ops and is rethrown once the native call returns.
[StructLayout(LayoutKind.Sequential)]
internal struct ProjBurstCtx
{
	public float PosX, PosY;
	public int Width, Height;
	public float CenterX, CenterY, Ai0;
	public int MaxTilesX, MaxTilesY;
}

internal static unsafe class ProjBurstBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, int* args);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_burst_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_ai_147_explosion(ProjBurstCtx* ctx, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_ground_explosion(ProjBurstCtx* ctx, float maxSpread, int fluff, int distFluff, int layerStart, int layerEnd, int layerJump, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_rainbow_explosion(ProjBurstCtx* ctx, int maxDustToDraw, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_golf_explosion(float cx, float cy, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_golf_cup_text_and_effects(int hx, int hy, int plr, int hits, int projid, IntPtr host);

	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static HostOp _op; // kept alive for the native side
	private static IntPtr _opPtr;
	internal static long Calls;
	private static Exception _pending;

	/// True when the bursts run natively: RUST_LIVE=1, the library loads and the layout agrees.
	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int size = trs_proj_burst_layout();
				if (size != Marshal.SizeOf<ProjBurstCtx>()) { Console.WriteLine("[PROJ-BURST] layout mismatch (native " + size + ", managed " + Marshal.SizeOf<ProjBurstCtx>() + "); the bursts stay managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[PROJ-BURST] Projectile.AI_147_Explosion, CreateGroundExplosion and DoRainbowCrystalStaffExplosion run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[PROJ-BURST] native bursts unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static float F(int bits) => *(float*)&bits;
	private static int B(float f) => *(int*)&f;
	private static Color C(int packed) => new Color { PackedValue = (uint)packed };

	private static int Op(int op, int a, int b, int* args)
	{
		if (_pending != null) return -1;
		try
		{
			return Op2(op, a, b, args);
		}
		catch (Exception e)
		{
			_pending = e;
			return -1;
		}
	}

	private static float GetDust(Dust d, int f) => f switch { 0 => d.velocity.X, 1 => d.velocity.Y, 2 => d.scale, 3 => d.fadeIn, 4 => d.position.X, _ => d.position.Y };

	private static void SetDust(Dust d, int f, float v)
	{
		switch (f)
		{
		case 0: d.velocity.X = v; break;
		case 1: d.velocity.Y = v; break;
		case 2: d.scale = v; break;
		case 3: d.fadeIn = v; break;
		case 4: d.position.X = v; break;
		default: d.position.Y = v; break;
		}
	}

	private static int Op2(int op, int a, int b, int* args)
	{
		switch (op)
		{
		case 1: return Main.rand.Next(a);
		case 2: return Main.rand.Next(a, b);
		case 3: { long bits = BitConverter.DoubleToInt64Bits(Main.rand.NextDouble()); args[0] = (int)bits; args[1] = (int)(bits >> 32); return 0; }
		case 10: return Dust.NewDust(new Vector2(F(args[0]), F(args[1])), args[2], args[3], args[4], F(args[5]), F(args[6]), args[7], C(args[8]), F(args[9]));
		case 11: return B(GetDust(Main.dust[a], b));
		case 12: SetDust(Main.dust[a], b, F(args[0])); return 0;
		case 13: Main.dust[a].noGravity = b != 0; return 0;
		case 14: Main.dust[a].color = C(b); return 0;
		case 15: return Dust.CloneDust(a).dustIndex;
		case 20: return Gore.NewGore(new Vector2(F(args[0]), F(args[1])), new Vector2(F(args[2]), F(args[3])), args[4], F(args[5]));
		case 21: { Gore g = Main.gore[a]; return B(b switch { 0 => g.velocity.X, 1 => g.velocity.Y, 4 => g.position.X, _ => g.position.Y }); }
		case 22:
		{
			Gore g = Main.gore[a]; float v = F(args[0]);
			switch (b) { case 0: g.velocity.X = v; break; case 1: g.velocity.Y = v; break; case 4: g.position.X = v; break; default: g.position.Y = v; break; }
			return 0;
		}
		case 30: { Tile t = Framing.GetTileSafely(a, b); return t.type | (t.active() ? 1 << 16 : 0); }
		case 31: return (Main.tileSolid[a] ? 1 : 0) | (Main.tileSolidTop[a] ? 2 : 0) | (Main.tileFrameImportant[a] ? 4 : 0);
		case 32: return WorldGen.KillTile_GetTileDustAmount(fail: true, Framing.GetTileSafely(a, b));
		case 33: return WorldGen.KillTile_MakeTileDust(a, b, Framing.GetTileSafely(a, b));
		case 40: Terraria.Audio.SoundEngine.PlaySound(Terraria.ID.SoundID.Item129, new Vector2(F(args[0]), F(args[1]))); return 0;
		case 41:
		{
			// GolfHelper.ContactListener.PutBallInCup_TextAndEffects' chat line (pristine GolfHelper.cs 122-133).
			int projid = args[0];
			string key = "Game.BallBounceResultGolf_Single";
			Terraria.Localization.NetworkText text;
			if (b != 1)
			{
				key = "Game.BallBounceResultGolf_Plural";
				text = Terraria.Localization.NetworkText.FromKey(key, Main.player[a].name, Terraria.Localization.NetworkText.FromKey(Lang.GetProjectileName(projid).Key), b);
			}
			else
			{
				text = Terraria.Localization.NetworkText.FromKey(key, Main.player[a].name, Terraria.Localization.NetworkText.FromKey(Lang.GetProjectileName(projid).Key));
			}
			Terraria.Chat.ChatHelper.DisplayMessage(text, Terraria.Chat.ChatColors.ServerMessage, byte.MaxValue);
			return 0;
		}
		default: return 0;
		}
	}

	private static ProjBurstCtx Pack(Projectile p)
	{
		Vector2 center = p.Center;
		return new ProjBurstCtx { PosX = p.position.X, PosY = p.position.Y, Width = p.width, Height = p.height, CenterX = center.X, CenterY = center.Y, Ai0 = p.ai[0], MaxTilesX = Main.maxTilesX, MaxTilesY = Main.maxTilesY };
	}

	private delegate int Call(ProjBurstCtx* ctx);

	private static bool Run(Projectile p, Call call)
	{
		ProjBurstCtx c = Pack(p);
		Exception se = _pending;
		_pending = null;
		int status;
		Exception pending;
		try
		{
			status = call(&c);
			pending = _pending;
		}
		finally
		{
			_pending = se;
		}
		Calls++;
		if (pending != null) throw new InvalidOperationException("native projectile burst: a managed call threw", pending);
		if (status == 1) { Console.WriteLine("[PROJ-BURST] native call refused; managed body runs"); return false; }
		if (status != 0) { Console.WriteLine("[PROJ-BURST] native call failed (status " + status + "); stays managed from now on"); _ready = 0; }
		return true;
	}

	private delegate int PlainCall(IntPtr host);

	// A call without a projectile (the golf cup effects).
	private static bool RunPlain(PlainCall call)
	{
		Exception se = _pending;
		_pending = null;
		int status;
		Exception pending;
		try
		{
			status = call(_opPtr);
			pending = _pending;
		}
		finally
		{
			_pending = se;
		}
		Calls++;
		if (pending != null) throw new InvalidOperationException("native golf burst: a managed call threw", pending);
		if (status == 1) { Console.WriteLine("[PROJ-BURST] native call refused; managed body runs"); return false; }
		if (status != 0) { Console.WriteLine("[PROJ-BURST] native call failed (status " + status + "); stays managed from now on"); _ready = 0; }
		return true;
	}

	internal static long GolfCalls;

	public static bool GolfExplosion(Vector2 center) { GolfCalls++; return RunPlain(h => trs_golf_explosion(center.X, center.Y, h)); }

	public static bool CupTextAndEffects(Point hit, int plr, int hits, int projid) { GolfCalls++; return RunPlain(h => trs_golf_cup_text_and_effects(hit.X, hit.Y, plr, hits, projid, h)); }

	public static bool Ai147Explosion(Projectile p) => Run(p, c => trs_proj_ai_147_explosion(c, _opPtr));

	public static bool GroundExplosion(Projectile p, float maxSpread, int fluff, int distFluff, int layerStart, int layerEnd, int layerJump) =>
		Run(p, c => trs_proj_ground_explosion(c, maxSpread, fluff, distFluff, layerStart, layerEnd, layerJump, _opPtr));

	public static bool RainbowExplosion(Projectile p) => Run(p, c => trs_proj_rainbow_explosion(c, Main.maxDustToDraw, _opPtr));
}
