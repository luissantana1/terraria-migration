using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 95 (Stardust cell growth): the host half of rust/crates/terraria_rs/src/npc/ai_095.rs. Presentation id
// 9500, service id 9500 (the style 95 block of npc.rs).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle95(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 9500 || id > 9599) return;
		switch (id)
		{
			case 9500:
			{
				float num1396 = 300f;
				Vector2 center40 = npc.Center;
				int num1398 = (int)(npc.ai[0] / (num1396 / 2f));
				for (int num1399 = 0; num1399 < num1398 + 1; num1399++)
				{
					if (Main.rand.Next(2) != 0)
					{
						int num1400 = 226;
						float num1401 = 0.4f;
						if (num1399 % 2 == 1)
						{
							num1400 = 226;
							num1401 = 0.65f;
						}
						Vector2 vector197 = center40 + ((float)Main.rand.NextDouble() * (MathF.PI * 2f)).ToRotationVector2() * (12f - (float)(num1398 * 2));
						int num1402 = Dust.NewDust(vector197 - Vector2.One * 12f, 24, 24, num1400, npc.velocity.X / 2f, npc.velocity.Y / 2f);
						Dust dust = Main.dust[num1402];
						dust.position -= new Vector2(2f);
						Main.dust[num1402].velocity = Vector2.Normalize(center40 - vector197) * 1.5f * (10f - (float)num1398 * 2f) / 10f;
						Main.dust[num1402].noGravity = true;
						Main.dust[num1402].scale = num1401;
						Main.dust[num1402].customData = npc;
					}
				}
				break;
			}
			default: return;
		}
		handled = true;
	}

	static partial void ServiceStyle95(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 9500 || id > 9599) return;
		switch (id)
		{
			case 9500: npc.Transform(c.Ints[1]); InvalidateContext(); break;
			default: return;
		}
		handled = true;
	}
}
