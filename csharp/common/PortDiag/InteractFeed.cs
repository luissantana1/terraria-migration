using System;
using System.Collections.Generic;
using System.Reflection;
using System.Text;

namespace Terraria.PortDiag;

// Plan 72, 10a visual follow-up round 9 (no snapshot bump): the interact feed, a down-frame before the snapshot, kind u8 = 0x94, every tick.
// It carries what the native draw needs from the linked local player and the snapshot does not hold:
//  - the cursor item icon (Main.DrawInterface_40_InteractItemIcon): cursorItemIconEnabled, Reversed, ID, Push, Text, and whether
//    Main.ItemIconCacheUpdate ran in the tick (with its item id); the client keeps the cache time and position itself (vanilla decrements
//    them in the draw);
//  - the tile and wall cracks (Main.DrawTileCracks): the local player's hitTile and hitReplace entries with damage >= 20.
// The host clears the icon fields at the start of each linked tick (Main.MouseOversClear's player part, run by the client's draw
// in vanilla) and the cache time, so a value set during the tick is this tick's.
//
// Layout (little-endian; the payload follows a u32 length):
//   0  kind u8 0x94
//   1  version u8 1
//   2  flags u8 (1 cursorItemIconEnabled, 2 cursorItemIconReversed, 4 ItemIconCacheUpdate ran this tick)
//   3  cursorItemIconID i32
//   7  cursorItemIconPush i32
//   11 cache item id i32
//   15 cursorItemIconText (u16 length, UTF-8)
//   then crack count u16, per crack (17 bytes): flags u8 (1 wall crack, 2 hitReplace), x i32, y i32, damage i32, crackStyle i32.
internal static class InteractFeed
{
	internal const byte Kind = 0x94;
	internal const byte Version = 1;
	internal const int CrackMax = 255;
	private static readonly FieldInfo CacheTime = typeof(Main).GetField("_itemIconCacheTime", BindingFlags.NonPublic | BindingFlags.Static);
	private static readonly FieldInfo CacheId = typeof(Main).GetField("_itemIconCacheSelectedItemID", BindingFlags.NonPublic | BindingFlags.Static);

	/// The start of a linked tick: MouseOversClear's player part, and the cache time (the draw's verification would decrement it).
	internal static void BeginTick(Player p)
	{
		if (p == null) return;
		p.cursorItemIconEnabled = false;
		p.cursorItemIconID = 0;
		p.cursorItemIconText = string.Empty;
		p.cursorItemIconPush = 0;
		p.cursorItemIconReversed = false;
		CacheTime?.SetValue(null, 0);
	}

	internal static byte[] Build()
	{
		int me = Math.Min(Math.Max(Main.myPlayer, 0), 254);
		Player p = Main.player[me];
		var b = new List<byte>(256);
		b.Add(Kind);
		b.Add(Version);
		bool cache = CacheTime != null && (int)CacheTime.GetValue(null) > 0;
		int flags = (p.cursorItemIconEnabled ? 1 : 0) | (p.cursorItemIconReversed ? 2 : 0) | (cache ? 4 : 0);
		b.Add((byte)flags);
		PutI32(b, p.cursorItemIconID);
		PutI32(b, p.cursorItemIconPush);
		PutI32(b, cache && CacheId != null ? (int)CacheId.GetValue(null) : 0);
		byte[] u = Encoding.UTF8.GetBytes(p.cursorItemIconText ?? "");
		int n = Math.Min(u.Length, 0xFFFF);
		b.Add((byte)n); b.Add((byte)(n >> 8));
		for (int i = 0; i < n; i++) b.Add(u[i]);
		int countAt = b.Count;
		b.Add(0); b.Add(0);
		int count = 0;
		// Draw order: hitReplace then hitTile, per kind (tiles, then walls): the client draws in the order of the records within a kind.
		for (int pass = 0; pass < 2 && count < CrackMax; pass++)
		{
			HitTile h = pass == 0 ? p.hitReplace : p.hitTile;
			if (h == null) continue;
			for (int kind = 1; kind <= 2; kind++)
				for (int i = 0; i < h.data.Length && count < CrackMax; i++)
				{
					HitTile.HitTileObject d = h.data[i];
					if (d.type != kind || d.damage < 20) continue;
					b.Add((byte)((kind == 2 ? 1 : 0) | (pass == 0 ? 2 : 0)));
					PutI32(b, d.X); PutI32(b, d.Y); PutI32(b, d.damage); PutI32(b, d.crackStyle);
					count++;
				}
		}
		b[countAt] = (byte)count; b[countAt + 1] = (byte)(count >> 8);
		byte[] o = new byte[4 + b.Count];
		uint len = (uint)b.Count;
		o[0] = (byte)len; o[1] = (byte)(len >> 8); o[2] = (byte)(len >> 16); o[3] = (byte)(len >> 24);
		b.CopyTo(o, 4);
		return o;
	}

	private static void PutI32(List<byte> b, int v)
	{
		b.Add((byte)v); b.Add((byte)(v >> 8)); b.Add((byte)(v >> 16)); b.Add((byte)(v >> 24));
	}
}
