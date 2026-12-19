using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Plan 72, 10a.7 item C (dresser window, no bump): the dresser feed, a down-frame before the snapshot, kind u8 = 0x8A (DresserKind).
// The window opens on the host (Player.cs, the tile-209 use calls Main.OpenClothesWindow from the local player's input), so the
// client only needs the state the window reads and the snapshot does not carry: Main.clothesWindow, the dresser's top-left
// (Main.interactedDresserTopLeftX/Y), whether the local player is in range of it and the tile is active (both host reads), the
// gate flags (Main.cs 45128), and the voice and gender of the appearance. There is no clothes list: vanilla's dresser draws the
// local player's own appearance (the snapshot carries the colours and the skin variant).
//
// Layout (payload after the u32 length, 20 bytes): kind u8 0x8A; flags u8 (bit 0 clothesWindow, bit 1 in range, bit 2 dresser
// active, bit 3 male, bit 4 npcChatText set, bit 5 playerInventory, bit 6 chest open, bit 7 npcShop open); flags2 u8 (bit 0 talkNPC
// set, bit 1 InGuideCraftMenu); one zero byte; voiceVariant i32 at 4; voicePitchOffset f32 at 8; the dresser's X i32 at 12; Y at 16.
internal static class DresserFeed
{
	internal const byte DresserKind = 0x8A;
	internal const int DresserBytes = 20;

	internal static byte[] Build()
	{
		Player lp = Main.myPlayer >= 0 && Main.myPlayer < Main.player.Length ? Main.player[Main.myPlayer] : null;
		int x = Main.interactedDresserTopLeftX, y = Main.interactedDresserTopLeftY;
		bool inRange = false, active = false;
		if (lp != null && x >= 0 && y >= 0 && x < Main.maxTilesX && y < Main.maxTilesY)
		{
			// Both are pure reads of the host state (the range test and the tile's active flag).
			inRange = lp.IsInInteractionRangeToMultiTileHitbox(x, y);
			active = Main.tile[x, y] != null && Main.tile[x, y].active();
		}
		bool talking = lp != null && lp.talkNPC != -1;
		bool male = lp != null && lp.Male;
		int voice = lp != null ? lp.voiceVariant : 0;
		float pitch = lp != null ? lp.voicePitchOffset : 0f;
		byte f1 = 0;
		f1 |= (byte)(Main.clothesWindow ? 1 : 0);
		f1 |= (byte)(inRange ? 2 : 0);
		f1 |= (byte)(active ? 4 : 0);
		f1 |= (byte)(male ? 8 : 0);
		f1 |= (byte)(!string.IsNullOrEmpty(Main.npcChatText) ? 16 : 0);
		f1 |= (byte)(Main.playerInventory ? 32 : 0);
		f1 |= (byte)(lp != null && lp.chest != -1 ? 64 : 0);
		f1 |= (byte)(Main.npcShop != 0 ? 128 : 0);
		byte f2 = (byte)((talking ? 1 : 0) | (Main.InGuideCraftMenu ? 2 : 0));
		byte[] b = new byte[4 + DresserBytes];
		uint len = (uint)DresserBytes;
		b[0] = (byte)len; b[1] = (byte)(len >> 8); b[2] = (byte)(len >> 16); b[3] = (byte)(len >> 24);
		int at = 4;
		b[at++] = DresserKind;
		b[at++] = f1;
		b[at++] = f2;
		b[at++] = 0;
		PutI32(b, ref at, voice);
		PutI32(b, ref at, BitConverter.SingleToInt32Bits(pitch));
		PutI32(b, ref at, x);
		PutI32(b, ref at, y);
		return b;
	}

	private static void PutI32(byte[] b, ref int at, int v)
	{
		for (int k = 0; k < 4; k++) b[at++] = (byte)(v >> (8 * k));
	}
}
