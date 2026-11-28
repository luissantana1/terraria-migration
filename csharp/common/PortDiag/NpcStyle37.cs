using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 37 (the Destroyer): the host half of rust/crates/terraria_rs/src/npc/ai_037.rs. Presentation ids
// 3700..3701, services 3700..3705. Bodies are the pristine AI_037_Destroyer code, `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle37(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 3700 || id > 3799) return;
		switch (id)
		{
			case 3700:
				for (int i = 0; i < 2; i++)
				{
					int num4 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 182, 0f, 0f, 100, default(Color), 2f);
					Main.dust[num4].noGravity = true;
					Main.dust[num4].noLight = true;
				}
				break;
			case 3701:
				Lighting.AddLight(c.Ints[1], c.Ints[2], 0.3f, 0.1f, 0.05f);
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle37(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 3700 || id > 3799) return;
		switch (id)
		{
			case 3700:
			{
				int prev = c.Ints[1];
				if (prev >= 0 && prev < Main.npc.Length && Main.npc[prev] != null)
				{
					result.IntValue = Main.npc[prev].alpha;
					result.FloatValue = Main.npc[prev].life;
				}
				result.BoolValue = B(NPC.IsMechQueenUp);
				break;
			}
			case 3701:
				npc.HitEffect();
				npc.checkDead();
				InvalidateContext();
				break;
			case 3702:
			{
				int num5 = 0;
				int num6 = npc.whoAmI;
				int destroyerSegmentsCount = NPC.GetDestroyerSegmentsCount();
				for (int j = 0; j <= destroyerSegmentsCount; j++)
				{
					int num7 = 135;
					if (j == destroyerSegmentsCount)
					{
						num7 = 136;
					}
					num5 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)(npc.position.X + (float)(npc.width / 2)), (int)(npc.position.Y + (float)npc.height), num7, npc.whoAmI);
					Main.npc[num5].ai[3] = npc.whoAmI;
					Main.npc[num5].realLife = npc.whoAmI;
					Main.npc[num5].ai[1] = num6;
					Main.npc[num6].ai[0] = num5;
					NetMessage.SendData(23, -1, -1, null, num5);
					num6 = num5;
				}
				InvalidateContext();
				break;
			}
			case 3703:
			{
				int attackDamage_ForProjectiles = npc.GetAttackDamage_ForProjectiles(22f, 18f);
				int num11 = 100;
				int num12 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], num11, attackDamage_ForProjectiles, 0f, Main.myPlayer);
				Main.projectile[num12].timeLeft = 300;
				break;
			}
			case 3704:
				for (int n = 0; n < Main.maxNPCs; n++)
				{
					if (Main.npc[n].aiStyle == npc.aiStyle)
					{
						Main.npc[n].active = false;
					}
				}
				InvalidateContext();
				break;
			case 3705:
			{
				NPC nPC = Main.npc[NPC.mechQueen];
				Vector2 mechQueenCenter = nPC.GetMechQueenCenter();
				Vector2 vector4 = new Vector2(0f, 100f);
				Vector2 spinningpoint = mechQueenCenter + vector4;
				float num30 = nPC.velocity.X * 0.025f;
				spinningpoint = spinningpoint.RotatedBy(num30, mechQueenCenter);
				npc.position = spinningpoint - npc.Size / 2f + nPC.velocity;
				npc.velocity = Vector2.Zero;
				npc.rotation = num30 * 0.75f + (float)Math.PI;
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
