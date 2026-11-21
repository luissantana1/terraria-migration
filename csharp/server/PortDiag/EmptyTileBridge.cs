using System;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

public static unsafe class EmptyTileBridge
{
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	private struct NativePlayer
	{
		public int X, Y, Width, Height;
		public byte Active, Dead, Ghost, Reserved;
	}

	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	private struct NativeNpc
	{
		public int X, Y, Width, Height;
		public byte Active, Reserved0, Reserved1, Reserved2;
	}

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_empty_tile(int x, int y, int ignoreTiles, NativePlayer* players, int playerCount, NativeNpc* npcs, int npcCount, out int result);

	private static long _calls, _mismatches;
	private static string _firstMismatch;

	public static long Calls => _calls;
	public static long Mismatches => _mismatches;

	public static bool Compare(int x, int y, bool ignoreTiles, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		TileGridBridge.EnsureForReader();
		if (sizeof(NativePlayer) != 20 || sizeof(NativeNpc) != 20)
			throw new InvalidOperationException("EmptyTile packed ABI layout mismatch");

		NativePlayer* players = stackalloc NativePlayer[255];
		for (int index = 0; index < 255; index++)
		{
			Player player = Main.player[index];
			players[index] = new NativePlayer {
				X = (int)player.position.X, Y = (int)player.position.Y,
				Width = player.width, Height = player.height,
				Active = player.active ? (byte)1 : (byte)0,
				Dead = player.dead ? (byte)1 : (byte)0,
				Ghost = player.ghost ? (byte)1 : (byte)0
			};
		}

		int npcCount = Main.maxNPCs;
		NativeNpc* npcs = stackalloc NativeNpc[npcCount];
		for (int index = 0; index < npcCount; index++)
		{
			NPC npc = Main.npc[index];
			npcs[index] = new NativeNpc {
				X = (int)npc.position.X, Y = (int)npc.position.Y,
				Width = npc.width, Height = npc.height,
				Active = npc.active ? (byte)1 : (byte)0
			};
		}

		int status = trs_empty_tile(x, y, ignoreTiles ? 1 : 0, players, 255, npcs, npcCount, out int raw);
		_calls++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp)
		{
			_mismatches++;
			if (_firstMismatch == null)
			{
				_firstMismatch = "MISMATCH tile=(" + x + "," + y + ") ignoreTiles=" + ignoreTiles + " csharp=" + csharp + " rust=" + rust + " status=" + status + " blocker=" + DescribeBlocker(x, y, ignoreTiles);
				Console.Error.WriteLine("[EMPTY-TILE] " + _firstMismatch);
			}
		}
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	private static string DescribeBlocker(int x, int y, bool ignoreTiles)
	{
		Tile tile = Main.tile[x, y];
		if (!ignoreTiles && tile.active()) return "tile type=" + tile.type + " inactive=" + tile.inActive();
		var target = new Microsoft.Xna.Framework.Rectangle(x * 16, y * 16, 16, 16);
		for (int index = 0; index < 255; index++)
		{
			Player player = Main.player[index];
			if (player.active && !player.dead && !player.ghost && target.Intersects(new Microsoft.Xna.Framework.Rectangle((int)player.position.X, (int)player.position.Y, player.width, player.height))) return "player=" + index;
		}
		for (int index = 0; index < Main.maxNPCs; index++)
		{
			NPC npc = Main.npc[index];
			if (npc.active && target.Intersects(new Microsoft.Xna.Framework.Rectangle((int)npc.position.X, (int)npc.position.Y, npc.width, npc.height))) return "npc=" + index;
		}
		return "none";
	}

	public static void Report()
	{
		if (TileGridBridge.On)
			Console.WriteLine("[EMPTY-TILE] summary calls=" + _calls + " mismatches=" + _mismatches + (_firstMismatch == null ? "" : " first=\"" + _firstMismatch + "\""));
	}
}
