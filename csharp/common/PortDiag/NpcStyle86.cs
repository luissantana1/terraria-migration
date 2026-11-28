using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 86 (Shadowflame Apparition 472, Ancient Cultist Squidhead 521), the host side of
// rust/crates/terraria_rs/src/npc/ai_086.rs (ids 8600..=8699). Pristine statements of the aiStyle == 86 block
// (NPC.cs 37618).
internal static unsafe partial class NpcBridge
{
	private const int Style86ServiceSeparate = 8600;
	private const int Style86Presentation472 = 8600, Style86Presentation521 = 8601;

	static partial void PresentationStyle86(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style86Presentation472:
			{
				if (c.Ints[1] != 0)
				{
					SoundEngine.PlaySound(SoundID.Item8, npc.Center);
					npc.position += npc.netOffset;
					for (int num1273 = 0; num1273 < 20; num1273++)
					{
						Vector2 center35 = npc.Center;
						center35.Y -= 18f;
						Vector2 vector163 = new Vector2(Main.rand.Next(-100, 101), Main.rand.Next(-100, 101));
						vector163.Normalize();
						vector163 *= (float)Main.rand.Next(0, 100) * 0.1f;
						center35 += vector163;
						vector163.Normalize();
						vector163 *= (float)Main.rand.Next(50, 90) * 0.2f;
						int num1274 = Dust.NewDust(center35, 1, 1, 27);
						Main.dust[num1274].velocity = -vector163 * 0.3f;
						Main.dust[num1274].alpha = 100;
						if (Main.rand.Next(2) == 0)
						{
							Main.dust[num1274].noGravity = true;
							Dust dust = Main.dust[num1274];
							dust.scale += 0.3f;
						}
					}
					npc.position -= npc.netOffset;
				}
				float num1276 = c.Floats[0];
				for (int num1277 = 0; (float)num1277 < num1276; num1277++)
				{
					if (Main.rand.Next(5) == 0)
					{
						npc.position += npc.netOffset;
						int num1278 = Dust.NewDust(npc.position, npc.width, npc.height, 27);
						Main.dust[num1278].alpha = 100;
						Dust dust = Main.dust[num1278];
						dust.velocity *= 0.3f;
						dust = Main.dust[num1278];
						dust.velocity += npc.velocity * 0.75f;
						Main.dust[num1278].noGravity = true;
						npc.position -= npc.netOffset;
					}
				}
				break;
			}
			case Style86Presentation521:
			{
				int bits = c.Ints[1];
				if ((bits & 1) != 0) SoundEngine.PlaySound(SoundID.Item8, npc.Center);
				if ((bits & 2) != 0)
				{
					int num1280 = 10;
					for (int num1281 = 0; num1281 < 2; num1281++)
					{
						npc.position += npc.netOffset;
						int num1282 = Dust.NewDust(npc.position - new Vector2(num1280), npc.width + num1280 * 2, npc.height + num1280 * 2, 228, 0f, 0f, 100, default(Color), 2f);
						Main.dust[num1282].noGravity = true;
						Main.dust[num1282].noLight = true;
						npc.position -= npc.netOffset;
					}
				}
				int num1296 = 10;
				npc.position += npc.netOffset;
				for (int num1297 = 0; num1297 < 1; num1297++)
				{
					int num1298 = Dust.NewDust(npc.position - new Vector2(num1296), npc.width + num1296 * 2, npc.height + num1296 * 2, 228, 0f, 0f, 100, default(Color), 2f);
					Main.dust[num1298].noGravity = true;
					Main.dust[num1298].noLight = true;
				}
				npc.position -= npc.netOffset;
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle86(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style86ServiceSeparate) return;
		for (int num1271 = 0; num1271 < Main.maxNPCs; num1271++)
		{
			if (num1271 == npc.whoAmI || !Main.npc[num1271].active || Main.npc[num1271].type != npc.type)
			{
				continue;
			}
			Vector2 vector162 = Main.npc[num1271].Center - npc.Center;
			if (!(vector162.Length() < 50f))
			{
				continue;
			}
			vector162.Normalize();
			if (vector162.X == 0f && vector162.Y == 0f)
			{
				if (num1271 > npc.whoAmI)
				{
					vector162.X = 1f;
				}
				else
				{
					vector162.X = -1f;
				}
			}
			vector162 *= 0.4f;
			npc.velocity -= vector162;
			NPC nPC3 = Main.npc[num1271];
			nPC3.velocity += vector162;
		}
		handled = true;
	}
}
