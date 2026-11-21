using System;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

public static class WorldGenSolidTileBridge
{
	public const int SolidTileKind = 0;
	public const int SolidTile2Kind = 1;
	public const int SolidTile3Kind = 2;
	public const int NoPlatformsKind = 3;
	public const int NoAttachKind = 4;
	public const int AllowBottomSlopeKind = 5;
	public const int AllowPlatformTopFrameKind = 6;
	public const int AllowTopSlopeKind = 7;
	public const int AllowLeftSlopeKind = 8;
	public const int AllowRightSlopeKind = 9;

	private static readonly string[] Names = { "SolidTile", "SolidTile2", "SolidTile3", "SolidTileNoPlatforms", "SolidTileNoAttach", "SolidTileAllowBottomSlope", "SolidTileAllowPlatformTopFrame", "SolidTileAllowTopSlope", "SolidTileAllowLeftSlope", "SolidTileAllowRightSlope" };
	private static readonly long[] CallsByKind = new long[Names.Length];
	private static readonly long[] MismatchesByKind = new long[Names.Length];
	private static string _firstMismatch;

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_worldgen_solid_tile(int predicate, int x, int y, int noDoors, int maxTilesX, int maxTilesY, out int result);

	public static long Calls(int kind) => CallsByKind[kind];
	public static long Mismatches(int kind) => MismatchesByKind[kind];

	private static bool Compare(int kind, int x, int y, bool noDoors, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		SolidCollisionBridge.EnsureRules();
		int status = trs_worldgen_solid_tile(kind, x, y, noDoors ? 1 : 0, Main.maxTilesX, Main.maxTilesY, out int raw);
		CallsByKind[kind]++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp)
		{
			MismatchesByKind[kind]++;
			if (_firstMismatch == null)
			{
				_firstMismatch = "MISMATCH " + Names[kind] + " call=" + CallsByKind[kind] + " tile=(" + x + "," + y + ") noDoors=" + noDoors + " csharp=" + csharp + " rust=" + rust + " status=" + status;
				Console.Error.WriteLine("[WORLDGEN-SOLID-TILE] " + _firstMismatch);
			}
		}
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	public static bool CompareSolidTile(int i, int j, bool noDoors, bool csharp) => Compare(SolidTileKind, i, j, noDoors, csharp);
	public static bool CompareSolidTile2(int i, int j, bool csharp) => Compare(SolidTile2Kind, i, j, false, csharp);
	public static bool CompareSolidTile3(int i, int j, bool csharp) => Compare(SolidTile3Kind, i, j, false, csharp);
	public static bool CompareNoPlatforms(int i, int j, bool csharp) => Compare(NoPlatformsKind, i, j, false, csharp);
	public static bool CompareNoAttach(int i, int j, bool csharp) => Compare(NoAttachKind, i, j, false, csharp);
	public static bool CompareAllowBottomSlope(int i, int j, bool csharp) => Compare(AllowBottomSlopeKind, i, j, false, csharp);
	public static bool CompareAllowPlatformTopFrame(int i, int j, bool csharp) => Compare(AllowPlatformTopFrameKind, i, j, false, csharp);
	public static bool CompareAllowTopSlope(int i, int j, bool csharp) => Compare(AllowTopSlopeKind, i, j, false, csharp);
	public static bool CompareAllowLeftSlope(int i, int j, bool csharp) => Compare(AllowLeftSlopeKind, i, j, false, csharp);
	public static bool CompareAllowRightSlope(int i, int j, bool csharp) => Compare(AllowRightSlopeKind, i, j, false, csharp);

	public static void Report()
	{
		if (!TileGridBridge.On) return;
		for (int i = 0; i < Names.Length; i++)
			Console.WriteLine("[WORLDGEN-SOLID-TILE] " + Names[i] + " calls=" + CallsByKind[i] + " mismatches=" + MismatchesByKind[i]);
		if (_firstMismatch != null) Console.WriteLine("[WORLDGEN-SOLID-TILE] first=\"" + _firstMismatch + "\"");
	}
}
