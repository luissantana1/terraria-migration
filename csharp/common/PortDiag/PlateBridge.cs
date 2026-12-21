using System;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Plan 72, 10b-7: `PressurePlateHelper` natively (`terraria_rs` `sim/plates.rs`) when RUST_LIVE=1 and the native tile grid is on.
// The rewriter mode `plates-native` makes `PressurePlateHelper.Update/Reset/ResetPlayer/UpdatePlayerPosition/DestroyPlate` and
// `WorldFile.SaveWeightedPressurePlates/LoadWeightedPressurePlates` call this bridge first; the native table then owns the pressed
// plates (the managed `PressurePlatesPressed` stays empty). The poke (`Wiring.HitSwitch` and its send) is the host operation.
[StructLayout(LayoutKind.Sequential)]
internal struct NativePlateWorld
{
	public int NetMode, MaxTilesX, MaxTilesY;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativePlatePlayer
{
	public int WhoAmI;
	public float PositionX, PositionY;
	public int Width, Height;
}

internal static unsafe class PlateBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int x, int y);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_plates_layout(int* sizes);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_plates_reset();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_plates_set_needs_first_update(int value);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_plates_update(NativePlateWorld* world, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_plates_reset_player(int player, NativePlateWorld* world, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_plates_destroy(int x, int y, NativePlateWorld* world, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_plates_update_player_position(NativePlatePlayer* player, NativePlateWorld* world, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_plates_count();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_plates_key(int index, int* x, int* y);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_plates_load_add(int x, int y);

	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	private static Exception _pending;

	/// True when the native table owns the pressed plates (RUST_LIVE=1, the native grid on, the layouts agree).
	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive || !TileGridBridge.On) return false;
			try
			{
				int* s = stackalloc int[2];
				trs_plates_layout(s);
				if (s[0] != Marshal.SizeOf<NativePlateWorld>() || s[1] != Marshal.SizeOf<NativePlatePlayer>()) { Console.WriteLine("[PLATES] layout mismatch; the pressure plates stay managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[PLATES] the weighted pressure plates run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[PLATES] native pressure plates unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static NativePlateWorld World() => new NativePlateWorld { NetMode = Main.netMode, MaxTilesX = Main.maxTilesX, MaxTilesY = Main.maxTilesY };

	private static int Op(int op, int x, int y)
	{
		if (_pending != null) return 0;
		try
		{
			// PressurePlateHelper.PokeLocation's body (the native side checks netMode != 1 first).
			Wiring.blockPlayerTeleportationForOneIteration = true;
			Wiring.HitSwitch(x, y);
			NetMessage.SendData(59, -1, -1, null, x, y);
			return 0;
		}
		catch (Exception e) { _pending = e; return 0; }
	}

	private static void Done(int status, string what)
	{
		Exception e = _pending;
		_pending = null;
		if (e != null) throw new InvalidOperationException("native pressure plates " + what + ": a host operation threw", e);
		if (status != 0) Console.WriteLine("[PLATES] native " + what + " failed (status " + status + ")");
	}

	public static void Update() { NativePlateWorld w = World(); Done(trs_plates_update(&w, _opPtr), "Update"); }

	public static void Reset() => Done(trs_plates_reset(), "Reset");

	public static void ResetPlayer(int player) { NativePlateWorld w = World(); Done(trs_plates_reset_player(player, &w, _opPtr), "ResetPlayer"); }

	public static void DestroyPlate(Point location) { NativePlateWorld w = World(); Done(trs_plates_destroy(location.X, location.Y, &w, _opPtr), "DestroyPlate"); }

	public static void UpdatePlayerPosition(Player player)
	{
		NativePlatePlayer p = new NativePlatePlayer { WhoAmI = player.whoAmI, PositionX = player.position.X, PositionY = player.position.Y, Width = player.width, Height = player.height };
		NativePlateWorld w = World();
		Done(trs_plates_update_player_position(&p, &w, _opPtr), "UpdatePlayerPosition");
	}

	/// `WorldFile.SaveWeightedPressurePlates`: the count, then the keys in vanilla's enumeration order.
	public static int Save(BinaryWriter writer)
	{
		int n = trs_plates_count();
		if (n < 0) n = 0;
		writer.Write(n);
		for (int i = 0; i < n; i++)
		{
			int x, y;
			trs_plates_key(i, &x, &y);
			writer.Write(x);
			writer.Write(y);
		}
		return (int)writer.BaseStream.Position;
	}

	/// `WorldFile.LoadWeightedPressurePlates`.
	public static void Load(BinaryReader reader)
	{
		Reset();
		trs_plates_set_needs_first_update(1);
		int num = reader.ReadInt32();
		for (int i = 0; i < num; i++) trs_plates_load_add(reader.ReadInt32(), reader.ReadInt32());
	}
}
