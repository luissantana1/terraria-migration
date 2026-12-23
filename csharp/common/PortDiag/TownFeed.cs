using System;
using System.Collections.Generic;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.GameContent;

namespace Terraria.PortDiag;

// Plan 72, 10b-12c and 10b-13 (user decision 2026-12-23, no snapshot bump): the town feed, a down-frame before the snapshot, kind u8 = 0x95,
// every tick: what `DrawNPCHousesInWorld`, `DrawNPCHousesInUI` and the mouse-carried NPC read of the managed host, and the map signal.
//
// Layout (little-endian; the payload follows a u32 length):
//   0  kind u8 0x95
//   1  version u8 1
//   2  flags u8 (1: `Player.TryOpeningFullscreenMap` ran this tick, so the client opens its map; 2: `resetMapFull`)
//   3  accepted u8: counts the room assignments (command kind 29) that succeeded, modulo 256
//   4  MapPylonTile i16 x 2
//   8  mapFullscreenPos f32 x 2, mapFullscreenScale f32
//   20 NPC count u16, per active NPC with a head (`GetHeadIndexSafe` > 0) or a town NPC: slot u8, flags u8 (1 homeless, 2 townNPC), type i32,
//      homeTileX i32, homeTileY i32, housingCategory i32, head index i32, FullName (u16 length, UTF-8)
//   then room count u16, per room of the town room manager: NPC type i32, x i32, y i32.
internal static class TownFeed
{
	internal const byte Kind = 0x95;
	internal const byte Version = 1;
	internal static int Accepted;
	private static readonly FieldInfo Pairs = typeof(TownRoomManager).GetField("_roomLocationPairs", BindingFlags.NonPublic | BindingFlags.Instance);

	internal static byte[] Build()
	{
		var b = new List<byte>(512) { 0, 0, 0, 0, Kind, Version, (byte)((Main.mapFullscreen ? 1 : 0) | (Main.resetMapFull ? 2 : 0)), (byte)Accepted };
		PutI16(b, Main.MapPylonTile.X); PutI16(b, Main.MapPylonTile.Y);
		foreach (float v in new[] { Main.mapFullscreenPos.X, Main.mapFullscreenPos.Y, Main.mapFullscreenScale }) PutI32(b, BitConverter.SingleToInt32Bits(v));
		// The map is the client's: the host's flag only carries the open request.
		Main.mapFullscreen = false;
		int at = b.Count, count = 0;
		b.Add(0); b.Add(0);
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			if (n == null || !n.active) continue;
			int head = TownNPCProfiles.GetHeadIndexSafe(n);
			if (head <= 0 && !n.townNPC) continue;
			b.Add((byte)i);
			b.Add((byte)((n.homeless ? 1 : 0) | (n.townNPC ? 2 : 0)));
			PutI32(b, n.type); PutI32(b, n.homeTileX); PutI32(b, n.homeTileY); PutI32(b, n.housingCategory); PutI32(b, head);
			byte[] name = Encoding.UTF8.GetBytes(n.FullName ?? "");
			PutI16(b, name.Length);
			b.AddRange(name);
			count++;
		}
		b[at] = (byte)count; b[at + 1] = (byte)(count >> 8);
		var rooms = Rooms();
		PutI16(b, rooms.Count);
		foreach (var (npc, x, y) in rooms) { PutI32(b, npc); PutI32(b, x); PutI32(b, y); }
		byte[] o = b.ToArray();
		int len = o.Length - 4;
		o[0] = (byte)len; o[1] = (byte)(len >> 8); o[2] = (byte)(len >> 16); o[3] = (byte)(len >> 24);
		return o;
	}

	private static List<(int, int, int)> Rooms()
	{
		var r = new List<(int, int, int)>();
		if (TownRoomsBridge.Live) r.AddRange(TownRoomsBridge.All());
		else if (Pairs?.GetValue(WorldGen.TownManager) is List<Tuple<int, Point>> l) foreach (var t in l) r.Add((t.Item1, t.Item2.X, t.Item2.Y));
		return r;
	}

	private static void PutI16(List<byte> b, int v) { b.Add((byte)v); b.Add((byte)(v >> 8)); }
	private static void PutI32(List<byte> b, int v) { b.Add((byte)v); b.Add((byte)(v >> 8)); b.Add((byte)(v >> 16)); b.Add((byte)(v >> 24)); }
}
