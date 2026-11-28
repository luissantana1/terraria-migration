using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 73 (Martian Turret), the host side of rust/crates/terraria_rs/src/npc/ai_073.rs (ids 7300..=7399).
internal static unsafe partial class NpcBridge
{
	private const int Style73PresentationWarmup = 7300, Style73PresentationLight = 7301;
	private const int Style73ServiceFire = 7300;

	static partial void PresentationStyle73(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style73PresentationWarmup:
			{
				float num1085 = c.Floats[0];
				Vector2 spinningpoint = new Vector2(0f, -30f);
				spinningpoint = spinningpoint.RotatedBy(num1085 * 1.5f * (MathF.PI * 2f)) * new Vector2(1f, 0.4f);
				for (int num1086 = 0; num1086 < 4; num1086++)
				{
					Vector2 vector125 = Vector2.Zero;
					float num1087 = 1f;
					if (num1086 == 0)
					{
						vector125 = Vector2.UnitY * -15f;
						num1087 = 0.15f;
					}
					if (num1086 == 1)
					{
						vector125 = Vector2.UnitY * -5f;
						num1087 = 0.3f;
					}
					if (num1086 == 2)
					{
						vector125 = Vector2.UnitY * 5f;
						num1087 = 0.6f;
					}
					if (num1086 == 3)
					{
						vector125 = Vector2.UnitY * 20f;
						num1087 = 0.45f;
					}
					int num1088 = Dust.NewDust(npc.Center, 0, 0, 226, 0f, 0f, 100, default(Color), 0.5f);
					Main.dust[num1088].noGravity = true;
					Main.dust[num1088].position = npc.Center + spinningpoint * num1087 + vector125;
					Main.dust[num1088].velocity = Vector2.Zero;
					spinningpoint *= -1f;
					num1088 = Dust.NewDust(npc.Center, 0, 0, 226, 0f, 0f, 100, default(Color), 0.5f);
					Main.dust[num1088].noGravity = true;
					Main.dust[num1088].position = npc.Center + spinningpoint * num1087 + vector125;
					Main.dust[num1088].velocity = Vector2.Zero;
				}
				Lighting.AddLight((int)npc.Center.X / 16, (int)(npc.Center.Y - 10f) / 16, 0.1f * num1085, 0.5f * num1085, 0.7f * num1085);
				break;
			}
			case Style73PresentationLight:
				Lighting.AddLight((int)npc.Center.X / 16, (int)(npc.Center.Y - 10f) / 16, 0.1f, 0.5f, 0.7f);
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle73(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style73ServiceFire) return;
		int num1089 = 35;
		num1089 = npc.GetAttackDamage_ForProjectiles(num1089, (float)num1089 * c.Floats[4]);
		Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], 435, num1089, 0f, Main.myPlayer);
		handled = true;
	}
}
