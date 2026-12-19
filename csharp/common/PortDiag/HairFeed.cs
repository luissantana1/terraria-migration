using System;
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Plan 72, 10a.7 item B (hair window, no bump): the hair feed, a down-frame before the snapshot, kind u8 = 0x89 (HairKind). Each
// tick the host sends the window's inputs that the snapshot does not carry: Main.hairWindow, LocalPlayer.discountAvailable,
// the saved hair of the window (Main.oldHairStyle, the private static, and oldHairColor), the shopping price adjustment, and
// the unlock list `Hairstyles.AvailableHairstyles` (refreshed by UpdateUnlocks, as vanilla does before the window draws).
//
// Layout (payload after the u32 length): kind u8 0x89; flags u8 (bit 0 hairWindow, bit 1 discountAvailable); oldHairStyle i32 at 2;
// oldHairColor r, g, b, a u8 x4 at 6; PriceAdjustment f32 at 10; the unlock count u16 at 14 (at most HairMax); then the ids as u16.
// Bounds: HairMax = 256 ids (vanilla has about 150); a longer list is cut and the count says so.
internal static class HairFeed
{
	internal const byte HairKind = 0x89;
	internal const int HairHeaderBytes = 16;
	internal const int HairMax = 256;

	private static readonly FieldInfo OldStyle = typeof(Main).GetField("oldHairStyle", BindingFlags.NonPublic | BindingFlags.Static);
	private static readonly FieldInfo OldColor = typeof(Main).GetField("oldHairColor", BindingFlags.NonPublic | BindingFlags.Static);

	internal static byte[] Build()
	{
		Player lp = Main.myPlayer >= 0 && Main.myPlayer < Main.player.Length ? Main.player[Main.myPlayer] : null;
		int oldStyle = OldStyle != null ? (int)OldStyle.GetValue(null) : 0;
		Color oldColor = OldColor != null ? (Color)OldColor.GetValue(null) : Color.White;
		float adjust = lp != null ? lp.currentShoppingSettings.PriceAdjustment : 1f;
		bool discount = lp != null && lp.discountAvailable;
		// UpdateUnlocks only rebuilds the helper's list (no RNG); vanilla runs it in DrawHairWindow.
		Main.Hairstyles.UpdateUnlocks();
		var ids = Main.Hairstyles != null ? Main.Hairstyles.AvailableHairstyles : new List<int>();
		int count = Math.Min(ids.Count, HairMax);
		int payload = HairHeaderBytes + 2 * count;
		byte[] b = new byte[4 + payload];
		uint len = (uint)payload;
		b[0] = (byte)len; b[1] = (byte)(len >> 8); b[2] = (byte)(len >> 16); b[3] = (byte)(len >> 24);
		int at = 4;
		b[at++] = HairKind;
		b[at++] = (byte)((Main.hairWindow ? 1 : 0) | (discount ? 2 : 0));
		for (int k = 0; k < 4; k++) b[at++] = (byte)(oldStyle >> (8 * k));
		b[at++] = oldColor.R; b[at++] = oldColor.G; b[at++] = oldColor.B; b[at++] = oldColor.A;
		int bits = BitConverter.SingleToInt32Bits(adjust);
		for (int k = 0; k < 4; k++) b[at++] = (byte)(bits >> (8 * k));
		b[at++] = (byte)count; b[at++] = (byte)(count >> 8);
		for (int i = 0; i < count; i++)
		{
			int id = ids[i];
			b[at++] = (byte)id; b[at++] = (byte)(id >> 8);
		}
		return b;
	}
}
