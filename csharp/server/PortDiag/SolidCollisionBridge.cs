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
		return PortDiagEnv.RustLive && status == 0 ? rust : csharp;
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
		return PortDiagEnv.RustLive && status == 0 ? rust : csharp;
	}

	// The rule tables are copied from vanilla's Main.tileSolid, Main.tileSolidTop, the TileID sets and the other
	// Main tables. Vanilla changes some of them at run time (WorldGen sets Main.tileSolid[484] and Liquid and
	// WaterfallManager switch Main.tileSolid[546] and others), so the tables are compared with the last copy sent on
	// every call and sent again when an entry differs. Sending them once left Rust with the table of the first call
	// (plan 70 8c1 part 8: a CanHitLine mismatch on tile 484 in the player census).
	private static byte[] _ruleSolid, _ruleTop, _rulePlatforms, _ruleNoAttach, _ruleClosedDoors, _ruleIgnoredStep, _ruleBleeding, _ruleSuffocate, _ruleHot;
	private static sbyte[] _ruleConveyor;
	private static int[] _ruleImmediate, _ruleConveyorSource;

	private static bool Put(byte[] table, int index, byte value)
	{
		if (table[index] == value) return false;
		table[index] = value;
		return true;
	}

	private static bool Put(sbyte[] table, int index, sbyte value)
	{
		if (table[index] == value) return false;
		table[index] = value;
		return true;
	}

	private static bool Put(int[] table, int index, int value)
	{
		if (table[index] == value) return false;
		table[index] = value;
		return true;
	}

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_mem_same(byte* a, byte* b, UIntPtr n);

	private static bool Same(bool[] now, byte[] sent) { fixed (bool* a = now) fixed (byte* b = sent) return trs_mem_same((byte*)a, b, (UIntPtr)sent.Length) != 0; }
	private static bool Same(int[] now, int[] sent) { fixed (int* a = now) fixed (int* b = sent) return trs_mem_same((byte*)a, (byte*)b, (UIntPtr)(sent.Length * 4)) != 0; }

	/// Step 11-0: whether every table equals the copy last sent (block compares: this runs before each native collision query).
	/// The tables keep their length, so the first `_ruleSolid.Length` entries are the ones that were sent.
	private static bool RulesUnchanged() =>
		Same(Main.tileSolid, _ruleSolid) && Same(Main.tileSolidTop, _ruleTop) && Same(Terraria.ID.TileID.Sets.Platforms, _rulePlatforms)
		&& Same(Main.tileNoAttach, _ruleNoAttach) && Same(Terraria.ID.TileID.Sets.ForAdvancedCollision.ClosedDoors, _ruleClosedDoors)
		&& Same(Terraria.ID.TileID.Sets.ConveyorDirection, _ruleConveyorSource) && Same(Terraria.ID.TileID.Sets.IgnoredByNpcStepUp, _ruleIgnoredStep)
		&& Same(Terraria.ID.TileID.Sets.TouchDamageBleeding, _ruleBleeding) && Same(Terraria.ID.TileID.Sets.Suffocate, _ruleSuffocate)
		&& Same(Terraria.ID.TileID.Sets.TouchDamageImmediate, _ruleImmediate) && Same(Terraria.ID.TileID.Sets.TouchDamageHot, _ruleHot);

	internal static void EnsureRules()
	{
		TileGridBridge.EnsureForReader();
		if (_rulesReady && RulesUnchanged()) return;
		int len = new[]{Main.tileSolid.Length,Main.tileSolidTop.Length,Terraria.ID.TileID.Sets.Platforms.Length,Main.tileNoAttach.Length,Terraria.ID.TileID.Sets.ForAdvancedCollision.ClosedDoors.Length,Terraria.ID.TileID.Sets.ConveyorDirection.Length,Terraria.ID.TileID.Sets.IgnoredByNpcStepUp.Length,Terraria.ID.TileID.Sets.TouchDamageBleeding.Length,Terraria.ID.TileID.Sets.Suffocate.Length,Terraria.ID.TileID.Sets.TouchDamageImmediate.Length,Terraria.ID.TileID.Sets.TouchDamageHot.Length}.Min();
		bool changed = !_rulesReady || _ruleSolid == null || _ruleSolid.Length != len;
		if (changed)
		{
			_ruleSolid = new byte[len]; _ruleTop = new byte[len]; _rulePlatforms = new byte[len]; _ruleNoAttach = new byte[len];
			_ruleClosedDoors = new byte[len]; _ruleIgnoredStep = new byte[len]; _ruleBleeding = new byte[len]; _ruleSuffocate = new byte[len]; _ruleHot = new byte[len];
			_ruleConveyor = new sbyte[len]; _ruleImmediate = new int[len];
		}
		byte[] solid = _ruleSolid, top = _ruleTop, platforms = _rulePlatforms, noAttach = _ruleNoAttach, closedDoors = _ruleClosedDoors;
		sbyte[] conveyor = _ruleConveyor; byte[] ignoredStep = _ruleIgnoredStep, bleeding = _ruleBleeding, suffocate = _ruleSuffocate, hot = _ruleHot; int[] immediate = _ruleImmediate;
		for (int i = 0; i < len; i++)
		{
			changed |= Put(solid, i, Main.tileSolid[i] ? (byte)1 : (byte)0);
			changed |= Put(top, i, Main.tileSolidTop[i] ? (byte)1 : (byte)0);
			changed |= Put(platforms, i, Terraria.ID.TileID.Sets.Platforms[i] ? (byte)1 : (byte)0);
			changed |= Put(noAttach, i, Main.tileNoAttach[i] ? (byte)1 : (byte)0);
			changed |= Put(closedDoors, i, Terraria.ID.TileID.Sets.ForAdvancedCollision.ClosedDoors[i] ? (byte)1 : (byte)0);
			changed |= Put(conveyor, i, (sbyte)Terraria.ID.TileID.Sets.ConveyorDirection[i]);
			changed |= Put(ignoredStep, i, Terraria.ID.TileID.Sets.IgnoredByNpcStepUp[i] ? (byte)1 : (byte)0);
			changed |= Put(bleeding, i, Terraria.ID.TileID.Sets.TouchDamageBleeding[i] ? (byte)1 : (byte)0);
			changed |= Put(suffocate, i, Terraria.ID.TileID.Sets.Suffocate[i] ? (byte)1 : (byte)0);
			changed |= Put(immediate, i, Terraria.ID.TileID.Sets.TouchDamageImmediate[i]);
			changed |= Put(hot, i, Terraria.ID.TileID.Sets.TouchDamageHot[i] ? (byte)1 : (byte)0);
		}
		_ruleConveyorSource = new int[len];
		Array.Copy(Terraria.ID.TileID.Sets.ConveyorDirection, _ruleConveyorSource, len);
		if (!changed) return;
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
