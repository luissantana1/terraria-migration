using System;
using System.Linq;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static unsafe class SolidCollisionBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_set_solid_rules(byte* solid, byte* solidTop, int len);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_set_platform_rules(byte* platforms, int len, int platformFrameWidth);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_set_no_attach_rules(byte* noAttach, int len);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_set_closed_door_rules(byte* closedDoors, int len);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_set_collision_completion_rules(sbyte* conveyor, byte* ignoredStep, byte* bleeding, byte* suffocate, int* immediate, byte* hot, int len);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_solid_collision(float x, float y, int width, int height, int maxTilesX, int maxTilesY, out int result);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_solid_collision_with_top(float x, float y, int width, int height, int acceptTopSurfaces, int maxTilesX, int maxTilesY, out int result);

	private static bool _rulesReady;
	private static long _calls;
	private static long _mismatches;
	private static long _topCalls;
	private static long _topMismatches;
	private static string _firstMismatch;

	public static long Calls => _calls;
	public static long Mismatches => _mismatches;
	public static long TopCalls => _topCalls;
	public static long TopMismatches => _topMismatches;

	public static bool Compare(Vector2 position, int width, int height, bool csharp)
	{
		if (!TileGridBridge.On)
		{
			return csharp;
		}
		EnsureRules();
		int status = trs_solid_collision(position.X, position.Y, width, height, Main.maxTilesX, Main.maxTilesY, out int raw);
		_calls++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp)
		{
			_mismatches++;
			if (_firstMismatch == null)
			{
				_firstMismatch = "MISMATCH SolidCollision call=" + _calls + " position=(" + position.X.ToString("R", System.Globalization.CultureInfo.InvariantCulture) + "," + position.Y.ToString("R", System.Globalization.CultureInfo.InvariantCulture) + ") size=" + width + "x" + height + " csharp=" + csharp + " rust=" + rust + " status=" + status;
				Console.Error.WriteLine("[SOLID-COLLISION] " + _firstMismatch);
			}
		}
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	public static bool CompareWithTop(Vector2 position, int width, int height, bool acceptTopSurfaces, bool csharp)
	{
		if (!TileGridBridge.On)
		{
			return csharp;
		}
		EnsureRules();
		int status = trs_solid_collision_with_top(position.X, position.Y, width, height, acceptTopSurfaces ? 1 : 0, Main.maxTilesX, Main.maxTilesY, out int raw);
		_topCalls++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp)
		{
			_topMismatches++;
			if (_firstMismatch == null)
			{
				_firstMismatch = "MISMATCH SolidCollisionWithTop call=" + _topCalls + " position=(" + position.X.ToString("R", System.Globalization.CultureInfo.InvariantCulture) + "," + position.Y.ToString("R", System.Globalization.CultureInfo.InvariantCulture) + ") size=" + width + "x" + height + " acceptTopSurfaces=" + acceptTopSurfaces + " csharp=" + csharp + " rust=" + rust + " status=" + status;
				Console.Error.WriteLine("[SOLID-COLLISION] " + _firstMismatch);
			}
		}
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	internal static void EnsureRules()
	{
		if (_rulesReady)
		{
			return;
		}
		TileGridBridge.EnsureForReader();
		int len = new[]{Main.tileSolid.Length,Main.tileSolidTop.Length,Terraria.ID.TileID.Sets.Platforms.Length,Main.tileNoAttach.Length,Terraria.ID.TileID.Sets.ForAdvancedCollision.ClosedDoors.Length,Terraria.ID.TileID.Sets.ConveyorDirection.Length,Terraria.ID.TileID.Sets.IgnoredByNpcStepUp.Length,Terraria.ID.TileID.Sets.TouchDamageBleeding.Length,Terraria.ID.TileID.Sets.Suffocate.Length,Terraria.ID.TileID.Sets.TouchDamageImmediate.Length,Terraria.ID.TileID.Sets.TouchDamageHot.Length}.Min();
		byte[] solid = new byte[len];
		byte[] top = new byte[len];
		byte[] platforms = new byte[len];
		byte[] noAttach = new byte[len];
		byte[] closedDoors = new byte[len];
		sbyte[] conveyor = new sbyte[len]; byte[] ignoredStep=new byte[len],bleeding=new byte[len],suffocate=new byte[len],hot=new byte[len]; int[] immediate=new int[len];
		for (int i = 0; i < len; i++)
		{
			solid[i] = Main.tileSolid[i] ? (byte)1 : (byte)0;
			top[i] = Main.tileSolidTop[i] ? (byte)1 : (byte)0;
			platforms[i] = Terraria.ID.TileID.Sets.Platforms[i] ? (byte)1 : (byte)0;
			noAttach[i] = Main.tileNoAttach[i] ? (byte)1 : (byte)0;
			closedDoors[i] = Terraria.ID.TileID.Sets.ForAdvancedCollision.ClosedDoors[i] ? (byte)1 : (byte)0;
			conveyor[i]=(sbyte)Terraria.ID.TileID.Sets.ConveyorDirection[i];ignoredStep[i]=Terraria.ID.TileID.Sets.IgnoredByNpcStepUp[i]?(byte)1:(byte)0;bleeding[i]=Terraria.ID.TileID.Sets.TouchDamageBleeding[i]?(byte)1:(byte)0;suffocate[i]=Terraria.ID.TileID.Sets.Suffocate[i]?(byte)1:(byte)0;immediate[i]=Terraria.ID.TileID.Sets.TouchDamageImmediate[i];hot[i]=Terraria.ID.TileID.Sets.TouchDamageHot[i]?(byte)1:(byte)0;
		}
		fixed (byte* pSolid = solid)
		fixed (byte* pTop = top)
		fixed (byte* pPlatforms = platforms)
		fixed (byte* pNoAttach = noAttach)
		fixed (byte* pClosedDoors = closedDoors)
		fixed (sbyte* pConveyor=conveyor) fixed(byte* pIgnored=ignoredStep) fixed(byte* pBleeding=bleeding) fixed(byte* pSuffocate=suffocate) fixed(int* pImmediate=immediate) fixed(byte* pHot=hot)
		{
			int status = trs_tile_grid_set_solid_rules(pSolid, pTop, len);
			if (status != 0)
			{
				throw new InvalidOperationException("Rust solid-collision rule setup failed: status=" + status + " len=" + len);
			}
			status = trs_tile_grid_set_platform_rules(pPlatforms, len, Terraria.ObjectData.TileObjectData.PlatformFrameWidth());
			if (status != 0)
			{
				throw new InvalidOperationException("Rust platform rule setup failed: status=" + status + " len=" + len);
			}
			status = trs_tile_grid_set_no_attach_rules(pNoAttach, len);
			if (status != 0)
			{
				throw new InvalidOperationException("Rust no-attach rule setup failed: status=" + status + " len=" + len);
			}
			status = trs_tile_grid_set_closed_door_rules(pClosedDoors, len);
			if (status != 0)
			{
				throw new InvalidOperationException("Rust closed-door rule setup failed: status=" + status + " len=" + len);
			}
			status=trs_tile_grid_set_collision_completion_rules(pConveyor,pIgnored,pBleeding,pSuffocate,pImmediate,pHot,len);
			if(status!=0)throw new InvalidOperationException("Rust collision-completion rule setup failed: status="+status+" len="+len);
		}
		_rulesReady = true;
	}

	public static void Report()
	{
		if (TileGridBridge.On)
		{
			Console.WriteLine("[SOLID-COLLISION] summary calls=" + _calls + " mismatches=" + _mismatches + " top_calls=" + _topCalls + " top_mismatches=" + _topMismatches + (_firstMismatch == null ? "" : " first=\"" + _firstMismatch + "\""));
		}
	}
}
