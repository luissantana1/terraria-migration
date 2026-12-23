using System;
using Terraria;

namespace Terraria.PortDiag;

// Plan 72, 10a.7 follow-up item 3f (visual state, no bump, no input bit): the host's tick-stepped animation statics the client
// draws with. Vanilla steps them in the update: `Main.DiscoR/G/B` and `DiscoStyle` in DoUpdate_AnimateDiscoRGB, `masterColor` and
// `masterColorDir` in DoUpdate_AnimateCursorColors (Main.cs 18424), `gFade` in DoUpdate_AnimateTileGlows (Main.cs 19773). The
// client cannot step them itself without the host's state, so the host sends the values after each tick's update.
//
// Frame (u32 length, then the payload, which is 20 bytes): kind u8 0x8B; DiscoR, DiscoG, DiscoB u8 (payload 1-3); DiscoStyle u8
// (4, 0-5); gFade u8 (5); masterColorDir u8 (6: 1, or 0xFF for -1); zero (7); masterColor f32 little-endian (8-11);
// demonTorch and martianLight f32 (12-15, 16-19): the tile glows' pulses (DoUpdate_AnimateTileGlows). A dedicated server steps none of
// these: LinkedLocal.StepVisualClocks runs vanilla's own steps once per linked tick.
internal static class VisualFeed
{
	internal const byte VisualKind = 0x8B;
	internal const int PayloadBytes = 20;

	internal static byte[] Build()
	{
		byte[] b = new byte[4 + PayloadBytes];
		uint len = (uint)PayloadBytes;
		b[0] = (byte)len; b[1] = (byte)(len >> 8); b[2] = (byte)(len >> 16); b[3] = (byte)(len >> 24);
		b[4] = VisualKind;
		b[5] = (byte)Main.DiscoR;
		b[6] = (byte)Main.DiscoG;
		b[7] = (byte)Main.DiscoB;
		b[8] = (byte)Main.instance.DiscoStyle;
		b[9] = Main.gFade;
		b[10] = (byte)(Main.masterColorDir < 0 ? 0xFF : 1);
		b[11] = 0;
		F32(b, 12, Main.masterColor); F32(b, 16, Main.demonTorch); F32(b, 20, Main.martianLight);
		return b;
	}

	private static void F32(byte[] b, int at, float v)
	{
		int bits = BitConverter.SingleToInt32Bits(v);
		for (int k = 0; k < 4; k++) b[at + k] = (byte)(bits >> (8 * k));
	}
}
