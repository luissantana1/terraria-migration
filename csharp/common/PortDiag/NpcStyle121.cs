using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 121 (Queen Slime): the host half of rust/crates/terraria_rs/src/npc/ai_121.rs. Presentation ids
// 12100..12105, service ids 12100..12103 (the style 121 block of npc.rs). Bodies are the pristine AI_121_QueenSlime code.
internal static unsafe partial class NpcBridge
{
	private static void Style121RingDust(NPC npc, float velocityScale)
	{
		Color newColor = NPC.AI_121_QueenSlime_GetDustColor();
		newColor.A = 150;
		for (int n = 0; n < 10; n++)
		{
			int num19 = Dust.NewDust(npc.position + Vector2.UnitX * -20f, npc.width + 40, npc.height, 4, npc.velocity.X, npc.velocity.Y, 50, newColor, 1.5f);
			Main.dust[num19].noGravity = true;
			Main.dust[num19].velocity *= velocityScale;
		}
	}

	static partial void PresentationStyle121(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 12100 || id > 12199) return;
		switch (id)
		{
			case 12100: Lighting.AddLight(npc.Center, 1f, 0.7f, 0.9f); break;
			case 12101: Style121RingDust(npc, 2f); break;
			case 12102: Gore.NewGore(npc.Center + new Vector2(-40f, -npc.height / 2), npc.velocity, 1258); break;
			case 12103: Style121RingDust(npc, 0.5f); break;
			case 12104:
				for (int l = 0; l < 4; l++)
				{
					Vector2 vector3 = npc.Bottom - new Vector2(Main.rand.NextFloatDirection() * 16f, Main.rand.Next(8));
					int num15 = Dust.NewDust(vector3, 2, 2, 31, npc.velocity.X, npc.velocity.Y, 40, NPC.AI_121_QueenSlime_GetDustColor(), 1.4f);
					Main.dust[num15].position = vector3;
					Main.dust[num15].noGravity = true;
					Main.dust[num15].velocity.Y = npc.velocity.Y * 0.9f;
					Main.dust[num15].velocity.X = ((Main.rand.Next(2) == 0) ? (-10f) : 10f) + Main.rand.NextFloatDirection() * 3f;
				}
				break;
			case 12105:
			{
				bool flag2 = c.Ints[1] != 0;
				float num8 = 100f;
				for (int j = 0; j < 4; j++)
				{
					Vector2 vector2 = npc.Center + Main.rand.NextVector2CircularEdge(num8, num8);
					if (!flag2) vector2 += new Vector2(0f, 20f);
					Vector2 v = vector2 - npc.Center;
					v = v.SafeNormalize(Vector2.Zero) * -8f;
					int num9 = Dust.NewDust(vector2, 2, 2, 31, v.X, v.Y, 40, NPC.AI_121_QueenSlime_GetDustColor(), 1.8f);
					Main.dust[num9].position = vector2;
					Main.dust[num9].noGravity = true;
					Main.dust[num9].alpha = 250;
					Main.dust[num9].velocity = v;
					Main.dust[num9].customData = npc;
				}
				break;
			}
			default: return;
		}
		handled = true;
	}

	static partial void ServiceStyle121(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 12100 || id > 12199) return;
		switch (id)
		{
			case 12100:
			{
				object[] args = new object[] { c.Ints[1] != 0, npc.localAI[1], npc.localAI[2] };
				bool ok = (bool)Kit12Method("AI_015_KingSlime_FindTeleportSpot").Invoke(npc, args);
				npc.localAI[1] = (float)args[1];
				npc.localAI[2] = (float)args[2];
				result.BoolValue = B(ok);
				break;
			}
			case 12101:
				SoundEngine.PlaySound(SoundID.Item167, npc.Center);
				if (Main.netMode != 1) Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Bottom, Vector2.Zero, 922, c.Ints[1], 0f, Main.myPlayer);
				for (int k = 0; k < 20; k++)
				{
					int num14 = Dust.NewDust(npc.Bottom - new Vector2(npc.width / 2, 30f), npc.width, 30, 31, npc.velocity.X, npc.velocity.Y, 40, NPC.AI_121_QueenSlime_GetDustColor());
					Main.dust[num14].noGravity = true;
					Main.dust[num14].velocity.Y = -5f + Main.rand.NextFloat() * -3f;
					Main.dust[num14].velocity.X *= 7f;
				}
				break;
			case 12102:
			{
				int num6 = c.Ints[1];
				int num7 = c.Ints[2];
				for (int i = 0; i < num7; i++)
				{
					Vector2 spinningpoint = new Vector2(9f, 0f);
					spinningpoint = spinningpoint.RotatedBy((float)(-i) * (MathF.PI * 2f) / (float)num6, Vector2.Zero);
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X, npc.Center.Y, spinningpoint.X, spinningpoint.Y, 926, c.Ints[3], 0f, Main.myPlayer);
				}
				break;
			}
			case 12103:
			{
				int num21 = Main.rand.Next(1, 3);
				for (int num22 = 0; num22 < num21; num22++)
				{
					int x = (int)(npc.position.X + (float)Main.rand.Next(npc.width - 32));
					int y = (int)(npc.position.Y + (float)Main.rand.Next(npc.height - 32));
					int num23 = 658;
					switch (Main.rand.Next(3))
					{
						case 0: num23 = 658; break;
						case 1: num23 = 659; break;
						case 2: num23 = 660; break;
					}
					int num24 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), x, y, num23);
					Main.npc[num24].SetDefaults(num23);
					// Entity.velocity is a property in the built tree: one component at a time, draws in pristine order.
					float minionVx = (float)Main.rand.Next(-15, 16) * 0.1f;
					Main.npc[num24].velocity = new Vector2(minionVx, Main.npc[num24].velocity.Y);
					float minionVy = (float)Main.rand.Next(-30, 1) * 0.1f;
					Main.npc[num24].velocity = new Vector2(Main.npc[num24].velocity.X, minionVy);
					Main.npc[num24].ai[0] = -500 * Main.rand.Next(3);
					Main.npc[num24].ai[1] = 0f;
					if (Main.netMode == 2 && num24 < Main.maxNPCs) NetMessage.SendData(23, -1, -1, null, num24);
				}
				InvalidateContext();
				break;
			}
			default: return;
		}
		handled = true;
	}
}
