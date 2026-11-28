using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 45 (AI_045_Golem, NPC.cs 19551): the host half of rust/crates/terraria_rs/src/npc/ai_045.rs (ids
// 4500..). Bodies are the pristine statements, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	private const int Style45PresentationVentDust = 4500, Style45PresentationLand = 4501;
	private const int Style45ServiceStart = 4500, Style45ServiceSpawnParts = 4501, Style45ServiceParts = 4502, Style45ServiceTorches = 4503;

	/// The `num` of AI_045 / style 46: GetMyBalance, the for-the-worthy bonus and the out-of-temple doubling.
	internal static float Style45Balance(NPC npc, float worthyBonus)
	{
		float num = npc.GetMyBalance();
		if (Main.getGoodWorld)
		{
			num += worthyBonus;
		}
		Player player = Main.player[npc.target];
		if ((!player.ZoneLihzhardTemple && !player.ZoneJungle) || (double)player.Center.Y < Main.worldSurface * 16.0)
		{
			num *= 2f;
		}
		return num;
	}

	static partial void PresentationStyle45(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style45PresentationVentDust:
			{
				bool flag2 = (c.Ints[1] & 2) != 0, flag3 = (c.Ints[1] & 4) != 0;
				npc.position += npc.netOffset;
				if (!flag2)
				{
					int num2 = Dust.NewDust(new Vector2(npc.Center.X - 80f * npc.scale, npc.Center.Y - 9f), 8, 8, 31, 0f, 0f, 100);
					Main.dust[num2].alpha += Main.rand.Next(100);
					Main.dust[num2].velocity *= 0.2f;
					Main.dust[num2].velocity.Y -= 0.5f + (float)Main.rand.Next(10) * 0.1f;
					Main.dust[num2].fadeIn = 0.5f + (float)Main.rand.Next(10) * 0.1f;
					if (Main.rand.Next(10) == 0)
					{
						num2 = Dust.NewDust(new Vector2(npc.Center.X - 80f * npc.scale, npc.Center.Y - 9f), 8, 8, 6);
						if (Main.rand.Next(20) != 0)
						{
							Main.dust[num2].noGravity = true;
							Main.dust[num2].scale *= 1f + (float)Main.rand.Next(10) * 0.1f;
							Main.dust[num2].velocity.Y--;
						}
					}
				}
				if (!flag3)
				{
					int num3 = Dust.NewDust(new Vector2(npc.Center.X + 62f * npc.scale, npc.Center.Y - 9f), 8, 8, 31, 0f, 0f, 100);
					Main.dust[num3].alpha += Main.rand.Next(100);
					Main.dust[num3].velocity *= 0.2f;
					Main.dust[num3].velocity.Y -= 0.5f + (float)Main.rand.Next(10) * 0.1f;
					Main.dust[num3].fadeIn = 0.5f + (float)Main.rand.Next(10) * 0.1f;
					if (Main.rand.Next(10) == 0)
					{
						num3 = Dust.NewDust(new Vector2(npc.Center.X + 62f * npc.scale, npc.Center.Y - 9f), 8, 8, 6);
						if (Main.rand.Next(20) != 0)
						{
							Main.dust[num3].noGravity = true;
							Main.dust[num3].scale *= 1f + (float)Main.rand.Next(10) * 0.1f;
							Main.dust[num3].velocity.Y--;
						}
					}
				}
				npc.position -= npc.netOffset;
				break;
			}
			case Style45PresentationLand:
				SoundEngine.PlaySound(SoundID.Item14, npc.position);
				for (int l = (int)npc.position.X - 20; l < (int)npc.position.X + npc.width + 40; l += 20)
				{
					for (int m = 0; m < 4; m++)
					{
						int num5 = Dust.NewDust(new Vector2(npc.position.X - 20f, npc.position.Y + (float)npc.height), npc.width + 20, 4, 31, 0f, 0f, 100, default, 1.5f);
						Main.dust[num5].velocity *= 0.2f;
					}
					int num6 = Gore.NewGore(new Vector2(l - 20, npc.position.Y + (float)npc.height - 8f), default, Main.rand.Next(61, 64));
					Main.gore[num6].velocity *= 0.4f;
				}
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle45(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style45ServiceStart:
				NPC.golemBoss = npc.whoAmI;
				result.FloatValue = Style45Balance(npc, 2f);
				break;
			case Style45ServiceSpawnParts:
				NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X - 84, (int)npc.Center.Y - 9, 247);
				NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X + 78, (int)npc.Center.Y - 9, 248);
				NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X - 3, (int)npc.Center.Y - 57, 246);
				InvalidateContext();
				break;
			case Style45ServiceParts:
			{
				int bits = 0;
				for (int i = 0; i < Main.maxNPCs; i++)
				{
					NPC nPC = Main.npc[i];
					if (nPC.active)
					{
						switch (nPC.type)
						{
							case 246: bits |= 1; break;
							case 247: bits |= 2; break;
							case 248: bits |= 4; break;
						}
					}
				}
				result.IntValue = bits;
				break;
			}
			case Style45ServiceTorches:
				for (int j = (int)(npc.position.X / 16f); (float)j < (npc.position.X + (float)npc.width) / 16f; j++)
				{
					for (int k = (int)(npc.position.Y / 16f); (float)k < (npc.position.Y + (float)npc.width) / 16f; k++)
					{
						Tile tile = Main.tile[j, k];
						if (tile != null && tile.active() && TileID.Sets.Torches[tile.type])
						{
							Main.tile[j, k].active(active: false);
							if (Main.netMode == 2)
							{
								NetMessage.SendTileSquare(-1, j, k);
							}
						}
					}
				}
				break;
			default:
				return;
		}
		handled = true;
	}
}
