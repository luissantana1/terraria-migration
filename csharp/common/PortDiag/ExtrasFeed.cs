using System;
using System.Collections.Generic;
using System.Text;

namespace Terraria.PortDiag;

// Plan 72, 10a.10 (2026-12-19, no snapshot bump): the scene extras feed, a down-frame before the snapshot, kind u8 = 0x8F
// (SceneExtrasKind). It carries what the audio driver's scene scan and the map's chest hover read and the snapshot does not hold:
// the local player's selected item type (inventory[selectedItem].type; the music box follows from it on the client), the torch
// and detector flags (happyFunTorchTime, detectCreature), and the names of the named world chests with their tile positions.
//
// Version 2 (plan 72, 10a.9 follow-up round 3, item 4): the world id (`Main.worldID`) follows the flags. The client derives the
// world's cavern monster types from it (`NPC.SetWorldSpecificMonstersByWorldID`), which the salamander's unlock rule reads.
//
// Layout (all integers little-endian; the payload follows a u32 length):
//   0  kind u8 0x8F
//   1  version u8 2
//   2  flags u8 (zero)
//   3  world id i32 (Main.worldID)
//   7  selected item type i32 (0 for air or none)
//   11 happy fun torch time u8 (0 or 1)
//   12 detector (detectCreature) u8 (0 or 1)
//   13 chest count u16, then per named chest: x u16, y u16, name length u8, name bytes (UTF-8, cut at 40 bytes).
internal static class ExtrasFeed
{
	internal const byte Kind = 0x8F;
	internal const byte Version = 2;
	private const int NameMax = 40;

	internal static byte[] Build()
	{
		int me = Math.Min(Math.Max(Main.myPlayer, 0), 254);
		Player p = Main.player[me];
		int selected = 0;
		if (p.inventory != null && p.selectedItem >= 0 && p.selectedItem < p.inventory.Length && p.inventory[p.selectedItem] != null)
			selected = p.inventory[p.selectedItem].type;

		var chests = new List<KeyValuePair<int, int>>();
		var names = new List<byte[]>();
		for (int i = 0; i < Main.chest.Length && chests.Count < 0xFFFF; i++)
		{
			Chest c = Main.chest[i];
			if (c == null || string.IsNullOrEmpty(c.name))
				continue;
			byte[] nb = Encoding.UTF8.GetBytes(c.name);
			if (nb.Length > NameMax)
				Array.Resize(ref nb, NameMax);
			chests.Add(new KeyValuePair<int, int>(c.x, c.y));
			names.Add(nb);
		}

		int size = 2 + 1 + 4 + 4 + 1 + 1 + 2;
		for (int k = 0; k < names.Count; k++)
			size += 2 + 2 + 1 + names[k].Length;
		byte[] b = new byte[4 + size];
		uint len = (uint)size;
		b[0] = (byte)len; b[1] = (byte)(len >> 8); b[2] = (byte)(len >> 16); b[3] = (byte)(len >> 24);
		int at = 4;
		b[at++] = Kind;
		b[at++] = Version;
		b[at++] = 0;
		PutI32(b, ref at, Main.worldID);
		PutI32(b, ref at, selected);
		b[at++] = (byte)(p.happyFunTorchTime ? 1 : 0);
		b[at++] = (byte)(p.detectCreature ? 1 : 0);
		PutU16(b, ref at, names.Count);
		for (int k = 0; k < names.Count; k++)
		{
			PutU16(b, ref at, chests[k].Key);
			PutU16(b, ref at, chests[k].Value);
			b[at++] = (byte)names[k].Length;
			Buffer.BlockCopy(names[k], 0, b, at, names[k].Length);
			at += names[k].Length;
		}
		return b;
	}

	private static void PutU16(byte[] b, ref int at, int v)
	{
		b[at++] = (byte)v;
		b[at++] = (byte)(v >> 8);
	}

	private static void PutI32(byte[] b, ref int at, int v)
	{
		b[at++] = (byte)v;
		b[at++] = (byte)(v >> 8);
		b[at++] = (byte)(v >> 16);
		b[at++] = (byte)(v >> 24);
	}
}
