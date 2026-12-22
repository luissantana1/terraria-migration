using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Plan 72, 10b-9h2d: the player's armour and accessory visuals run natively (`terraria_rs` `player_visuals`): `UpdateVisibleAccessories` (with
// `ItemIsVisuallyIncompatible` and `UpdateVisibleAccessory`), `SetMatch`, `SetArmorEffectVisuals`, `ApplyArmorSoundAndDustChanges`,
// `ShouldDrawFootball`, and unit 58's glue around them (the hermes step-sound defaults 258103, the PlayerFrame mount block 258104, the football arm
// 258105). The player stays managed: every field read and write is one host operation by field id (`PlayerVisualFields`, generated with the Rust
// ids by tools/gen-player-visuals.py); the mount's methods, the dust and `SetCompositeArmBack` are managed calls made in place. The rewriter mode
// `player-visuals-native` hooks the five Player methods under `Live`; unit 58's service handlers call the glue entries here when `Live`. With
// RUST_LIVE off, or when the library fails, the managed code runs unchanged. A host exception stops the native side at once and is rethrown.
internal static unsafe class PlayerVisualsBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int f, int a, int v, int* args);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_player_visuals(int e, IntPtr host, int* result);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_set_match(int slot, int head, int body, int legs, int male, int mountActive, int mountType, int* result);

	private const int THREW = int.MinValue;
	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	internal static long Calls;
	private static Player _p, _d;
	private static Exception _pending;

	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int* r = stackalloc int[2];
				trs_set_match(0, 0, 0, 0, 1, 0, 0, r);
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[PLAYER-VISUALS] UpdateVisibleAccessories, SetMatch, SetArmorEffectVisuals, ApplyArmorSoundAndDustChanges, ShouldDrawFootball and unit 58's glue run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[PLAYER-VISUALS] native player visuals unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static float F(int bits) => *(float*)&bits;

	private static int Op(int op, int f, int a, int v, int* args)
	{
		try
		{
			Player p = _p;
			switch (op)
			{
			case 1: return PlayerVisualFields.Get(p, _d, f, a);
			case 2: PlayerVisualFields.Set(p, f, a, v); return 0;
			case 3: return Main.rand.Next(a);
			case 10: return p.mount.CanHover() ? 1 : 0;
			case 11: p.mount.TryBeginningFlight(p, a); return 0;
			case 12: p.mount.UpdateFrame(p, a, p.velocity); return 0;
			case 13: p.mount.TryLanding(p); return 0;
			case 14: return p.mount.GetIntendedGroundedFrame(p);
			case 15:
			{
				int n = Dust.NewDust(new Vector2(F(args[0]), F(args[1])), 20, 10, 64, F(args[2]), F(args[3]), 255);
				Main.dust[n].velocity *= 0.1f;
				Main.dust[n].noLight = true;
				return 0;
			}
			case 16: p.SetCompositeArmBack(enabled: true, Player.CompositeArmStretchAmount.Full, F(v)); return 0;
			default: throw new InvalidOperationException("unknown player visuals op " + op);
			}
		}
		catch (Exception e)
		{
			_pending = e;
			return THREW;
		}
	}

	private static bool Run(Player p, Player d, int entry, out int result)
	{
		Player sp = _p, sd = _d; Exception se = _pending;
		_p = p; _d = d; _pending = null;
		int r = 0, status;
		Exception e;
		try
		{
			status = trs_player_visuals(entry, _opPtr, &r);
			e = _pending;
		}
		finally
		{
			_p = sp; _d = sd; _pending = se;
		}
		Calls++;
		result = r;
		if (status == 2 && e != null) throw new InvalidOperationException("native player visuals: a managed call threw", e);
		if (status == 1) { Console.WriteLine("[PLAYER-VISUALS] native call refused; managed body runs"); return false; }
		if (status != 0) { Console.WriteLine("[PLAYER-VISUALS] native call failed (status " + status + "); stays managed from now on"); _ready = 0; }
		return true;
	}

	public static bool UpdateVisibleAccessories(Player p) => Run(p, p, 0, out _);
	public static bool SetArmorEffectVisuals(Player p, Player drawPlayer) => Run(p, drawPlayer, 1, out _);
	public static bool ApplyArmorSoundAndDustChanges(Player p) => Run(p, p, 2, out _);

	public static bool ShouldDrawFootball(Player p, out bool result)
	{
		bool ran = Run(p, p, 3, out int r);
		result = r != 0;
		return ran;
	}

	/// Unit 58's service 258103.
	public static bool HermesAndArmorSound(Player p) => Run(p, p, 4, out _);
	/// Unit 58's service 258105.
	public static bool Football(Player p) => Run(p, p, 5, out _);
	/// Unit 58's service 258104 (the caller answers `mount.BodyFrame`).
	public static bool MountBlock(Player p) => Run(p, p, 6, out _);

	/// The `SetMatch` hook.
	public static bool SetMatch(Player.SetMatchRequest request, ref bool somethingSpecial, out int result)
	{
		int* r = stackalloc int[2];
		// Vanilla reads `request.Player.mount` only for a head-201 request (slot 0): read it only then (a null player elsewhere stays fine).
		bool mountActive = false; int mountType = 0;
		if (request.ArmorSlotRequested != 1 && request.ArmorSlotRequested != 2 && request.ArmorSlotRequested == 0 && request.Head == 201) { mountActive = request.Player.mount.Active; mountType = mountActive ? request.Player.mount.Type : 0; }
		trs_set_match(request.ArmorSlotRequested, request.Head, request.Body, request.Legs, request.Male ? 1 : 0, mountActive ? 1 : 0, mountType, r);
		result = r[0];
		if (r[1] >= 0) somethingSpecial = r[1] != 0;
		return true;
	}
}
