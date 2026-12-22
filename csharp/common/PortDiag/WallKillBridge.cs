using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10b-9h2: breaking a wall runs natively (`terraria_rs` `wall_kill`). 9h2a: `WorldGen.KillWall_MakeWallDust` chooses its dust natively
// (the generated per-wall table with every `genRand` draw in vanilla's order, `genRand` being `Main.rand` drawn through `Op`), then the spawn tail
// below makes the `Dust.NewDust` call and its writes as vanilla does; `KillWall_PlaySounds` chooses natively and plays here. The rewriter mode
// `wall-kill-native` makes the first statement of both private methods a call here under `Live`; with RUST_LIVE off, or when the library fails,
// the managed bodies run unchanged.
internal static unsafe class WallKillBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_wall_dust_choose(int w, IntPtr host, int* result);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_wall_sound(int w);

	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	internal static long CallsDust, CallsSound;

	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				trs_wall_sound(0);
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[WALL-KILL] KillWall_MakeWallDust and KillWall_PlaySounds run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[WALL-KILL] native wall breaking unavailable, stays managed: " + e.Message);
				return false;
			}
		}
	}

	private static int Op(int op, int a, int b) => op == 1 ? Main.rand.Next(a) : Main.rand.Next(a, b);

	/// The `KillWall_MakeWallDust` hook: true when the native choice ran (and the spawn below was made).
	public static bool TryMakeWallDust(int i, int j, Tile tileCache)
	{
		int* r = stackalloc int[2];
		int status = trs_wall_dust_choose(tileCache.wall, _opPtr, r);
		if (status != 0)
		{
			Console.WriteLine("[WALL-KILL] native wall dust failed (status " + status + "); it stays managed from now on");
			_ready = 0;
			return status == 2; // a panic after draws: the managed body must not draw again
		}
		CallsDust++;
		int num = r[1];
		switch (r[0])
		{
		case 1: Main.dust[Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num)].velocity *= 0.4f; break;
		case 2: { int num2 = Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, 66, 0f, 0f, 100, new Color(Main.DiscoR, Main.DiscoG, Main.DiscoB), 0.75f); Main.dust[num2].noGravity = true; break; }
		case 3: Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num, 0f, 0f, 75, new Color(0, 80, 255, 100), 0.75f); break;
		case 4: Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num); break;
		}
		return true;
	}

	/// The `KillWall_PlaySounds` hook.
	public static bool TryPlaySounds(int i, int j, Tile tileCache)
	{
		CallsSound++;
		int s = trs_wall_sound(tileCache.wall);
		if (s == -25) SoundEngine.PlaySound(SoundID.NPCHit25, i * 16, j * 16);
		else SoundEngine.PlaySound(s, i * 16, j * 16);
		return true;
	}
}
