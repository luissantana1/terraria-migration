using Microsoft.Xna.Framework;
using Terraria.Chat;
using Terraria.Localization;

namespace Terraria.PortDiag;

// NPC AI style 11 (Skeletron's head): the host half of rust/crates/terraria_rs/src/npc/ai_011.rs (ids 1100..). The bodies
// are the pristine statements of the style 11 block of NPC.AI() (NPC.cs 22022), with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	private const int Style11PresentationTaunt = 1100, Style11PresentationDust = 1101;
	private const int Style11ServiceSpawnHands = 1100, Style11ServiceSkull = 1101, Style11ServiceRedHatSpawn = 1102, Style11ServiceDamageLerp = 1103;

	static partial void PresentationStyle11(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style11PresentationTaunt:
				ChatHelper.BroadcastChatMessage(NetworkText.FromKey("SkeletronText.Taunt" + c.Ints[1]), new Color(255, 0, 0));
				break;
			case Style11PresentationDust:
			{
				Vector2 velocity = npc.velocity;
				int num204 = Dust.NewDust(new Vector2(npc.position.X + (float)(npc.width / 2) - 15f - velocity.X * 5f, npc.position.Y + (float)npc.height - 2f), 30, 10, 5, (0f - velocity.X) * 0.2f, 3f, 0, default, 2f);
				Main.dust[num204].noGravity = true;
				Main.dust[num204].velocity.X *= 1.3f;
				Main.dust[num204].velocity.X += velocity.X * 0.4f;
				Main.dust[num204].velocity.Y += 2f + velocity.Y;
				for (int num205 = 0; num205 < 2; num205++)
				{
					num204 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 120f), npc.width, 60, 5, velocity.X, velocity.Y, 0, default, 2f);
					Main.dust[num204].noGravity = true;
					Dust dust = Main.dust[num204];
					dust.velocity -= velocity;
					Main.dust[num204].velocity.Y += 5f;
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle11(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style11ServiceSpawnHands:
			{
				int whoAmI = npc.whoAmI;
				int num172 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)(npc.position.X + (float)(npc.width / 2)), (int)npc.position.Y + npc.height / 2, 36, whoAmI);
				Main.npc[num172].ai[0] = -1f;
				Main.npc[num172].ai[1] = whoAmI;
				Main.npc[num172].target = npc.target;
				Main.npc[num172].netUpdate = true;
				num172 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)(npc.position.X + (float)(npc.width / 2)), (int)npc.position.Y + npc.height / 2, 36, whoAmI);
				Main.npc[num172].ai[0] = 1f;
				Main.npc[num172].ai[1] = whoAmI;
				Main.npc[num172].ai[3] = 150f;
				Main.npc[num172].target = npc.target;
				Main.npc[num172].netUpdate = true;
				InvalidateContext();
				break;
			}
			case Style11ServiceSkull:
			{
				int attackDamage_ForProjectiles = npc.GetAttackDamage_ForProjectiles(17f, 17f);
				int num181 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], 270, attackDamage_ForProjectiles, 0f, Main.myPlayer, -1f);
				Main.projectile[num181].timeLeft = 300;
				break;
			}
			case Style11ServiceRedHatSpawn:
				if (NPC.CountNPCS(32) < c.Ints[1])
				{
					for (int num193 = 0; num193 < 1000; num193++)
					{
						int num194 = (int)(npc.Center.X / 16f) + Main.rand.Next(-50, 51);
						int num195 = (int)(npc.Center.Y / 16f) + Main.rand.Next(-50, 51);
						if (!WorldGen.InWorld(num194, num195))
						{
							continue;
						}
						for (; num195 < Main.maxTilesY - 10 && !WorldGen.SolidTile(num194, num195); num195++)
						{
						}
						num195--;
						if (!WorldGen.SolidTile(num194, num195))
						{
							int num196 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), num194 * 16 + 8, num195 * 16, 32);
							if (Main.netMode == 2 && num196 < Main.maxNPCs)
							{
								NetMessage.SendData(23, -1, -1, null, num196);
							}
							InvalidateContext();
							break;
						}
					}
				}
				break;
			case Style11ServiceDamageLerp:
				result.IntValue = npc.GetAttackDamage_LerpBetweenFinalValues(c.Floats[0], c.Floats[1]);
				break;
			default:
				return;
		}
		handled = true;
	}
}
