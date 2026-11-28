using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 79 (Moon Lord's head): the host half of rust/crates/terraria_rs/src/npc/ai_079.rs. Presentation ids
// 7900..7901, service ids 7900..7903 (the style 79 block of npc.rs). Bodies are the pristine AI_079_MoonLordHead code.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle79(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 7900 || id > 7999) return;
		switch (id)
		{
			case 7900: npc.HitEffect(); break;
			case 7901: Kit12EyeChargeDust(npc, c.Ints[1], new Vector2(27f, 59f)); break;
			default: return;
		}
		handled = true;
	}

	/// The Moon Lord eye-charge dust (heads and true eyes share the body; `vector` is the eye size).
	private static void Kit12EyeChargeDust(NPC npc, int num9, Vector2 vector)
	{
		Vector2 center = npc.Center;
		for (int j = 0; j < 1 + num9; j++)
		{
			int num10 = 229;
			float num11 = 0.8f;
			if (j % 2 == 1)
			{
				num10 = 229;
				num11 = 1.65f;
			}
			Vector2 vector2 = center + ((float)Main.rand.NextDouble() * (MathF.PI * 2f)).ToRotationVector2() * vector / 2f;
			int num12 = Dust.NewDust(vector2 - Vector2.One * 8f, 16, 16, num10, npc.velocity.X / 2f, npc.velocity.Y / 2f);
			Main.dust[num12].velocity = Vector2.Normalize(center - vector2) * 3.5f * (10f - (float)num9 * 2f) / 10f;
			Main.dust[num12].noGravity = true;
			Main.dust[num12].scale = num11;
			Main.dust[num12].customData = npc;
		}
	}

	static partial void ServiceStyle79(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 7900 || id > 7999) return;
		switch (id)
		{
			case 7900: Kit12RefreshPeer(c.Ints[1]); break;
			case 7901: npc.PopAllAttachedProjectilesAndTakeDamageForThem(); InvalidateContext(); break;
			case 7902:
				for (int k = 0; k < 30; k++)
				{
					if (!WorldGen.SolidTile((int)(npc.Center.X / 16f), (int)(npc.Center.Y / 16f)))
					{
						Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X, npc.Center.Y, (float)Main.rand.Next(-1599, 1600) * 0.01f, (float)Main.rand.Next(-1599, 1) * 0.01f, 1021, 70, 10f);
					}
				}
				break;
			case 7903:
			{
				float num = c.Ints[1];
				Vector2 vector3 = new Vector2(0f, 216f);
				if (num == 0f)
				{
					Vector2 vector4 = npc.Center + vector3;
					for (int l = 0; l < 255; l++)
					{
						Player player = Main.player[l];
						if (player.active && !player.dead && Vector2.Distance(player.Center, vector4) <= 3000f)
						{
							Vector2 vector5 = Main.player[npc.target].Center - vector4;
							if (vector5 != Vector2.Zero) vector5.Normalize();
							Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vector4.X, vector4.Y, vector5.X, vector5.Y, 456, 0, 0f, Main.myPlayer, npc.whoAmI + 1, l);
						}
					}
				}
				if (num == 120f || num == 180f || num == 240f)
				{
					for (int m = 0; m < 1000; m++)
					{
						Projectile projectile = Main.projectile[m];
						if (projectile.active && projectile.type == 456 && Main.player[(int)projectile.ai[1]].FindBuffIndex(145) != -1)
						{
							Vector2 center2 = Main.player[npc.target].Center;
							int num16 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)center2.X, (int)center2.Y, 401);
							Main.npc[num16].netUpdate = true;
							Main.npc[num16].ai[0] = npc.whoAmI + 1;
							Main.npc[num16].ai[1] = projectile.key;
						}
					}
					InvalidateContext();
				}
				break;
			}
			default: return;
		}
		handled = true;
	}
}
