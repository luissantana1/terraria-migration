using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 114 (dragonflies), the host side of rust/crates/terraria_rs/src/npc/ai_114.rs (ids 11400..11499). Both
// services are the pristine NPC.AI_114_Dragonflies code for that spot, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	static partial void ServiceStyle114(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 11400: // the flee scan; bool = something was near
			{
				float num6 = 0f;
				Vector2 zero = Vector2.Zero;
				for (int k = 0; k < Main.maxNPCs; k++)
				{
					NPC nPC = Main.npc[k];
					if (nPC.active && nPC.damage > 0 && !nPC.friendly && nPC.Hitbox.Distance(npc.Center) <= 100f)
					{
						num6++;
						zero += npc.DirectionFrom(nPC.Center);
					}
				}
				for (int l = 0; l < 255; l++)
				{
					Player player = Main.player[l];
					if (player.active && player.Hitbox.Distance(npc.Center) <= 150f)
					{
						num6++;
						zero += npc.DirectionFrom(player.Center);
					}
				}
				result.BoolValue = B(num6 > 0f);
				if (num6 > 0f)
				{
					float num7 = 2f;
					zero /= num6;
					zero *= num7;
					npc.velocity += zero;
					if (npc.velocity.Length() > 16f)
					{
						npc.velocity = npc.velocity.SafeNormalize(Vector2.Zero) * 16f;
					}
					Vector2 vector2 = npc.Center + zero * 10f;
					npc.ai[1] = -10f;
					npc.ai[0] = 1f;
					npc.ai[2] = vector2.X;
					npc.ai[3] = vector2.Y;
					npc.netUpdate = true;
				}
				handled = true;
				return;
			}
			case 11401: // the perch search (non-client, within 16 px of home)
			{
				handled = true;
				int maxValue = 30;
				if (Main.tile[(int)npc.ai[2] / 16, (int)npc.ai[3] / 16].type != 519)
				{
					maxValue = 4;
				}
				if (Main.rand.Next(maxValue) != 0)
				{
					return;
				}
				int cattailX = (int)npc.ai[2];
				int cattailY = (int)npc.ai[2];
				if (NPC.FindCattailTop((int)npc.ai[2] / 16, (int)npc.ai[3] / 16, out cattailX, out cattailY))
				{
					npc.ai[2] = cattailX * 16;
					npc.ai[3] = cattailY * 16;
					npc.netUpdate = true;
					return;
				}
				int num8 = (int)(npc.Center.X / 16f);
				int m;
				for (m = (int)(npc.Center.Y / 16f); !WorldGen.SolidTile(num8, m) && (double)m < Main.worldSurface; m++)
				{
				}
				m -= Main.rand.Next(3, 6);
				npc.ai[2] = num8 * 16;
				npc.ai[3] = m * 16;
				npc.netUpdate = true;
				return;
			}
		}
	}
}
