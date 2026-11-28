using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 26 (AI_026_Unicorns, NPC.cs 63111): the host half of rust/crates/terraria_rs/src/npc/ai_026.rs (ids
// 2600..). Bodies are the pristine statements, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	private const int Style26Presentation315Fx = 2600, Style26PresentationHitEffect = 2601, Style26Presentation423Charge = 2602, Style26Presentation423Burst = 2603, Style26Presentation423Run = 2604;
	private const int Style26Service315Shot = 2600, Style26Service423Shot = 2601, Style26ServiceDesert = 2602, Style26ServiceSandstorm = 2603, Style26ServicePumpkin = 2604;

	static partial void PresentationStyle26(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style26Presentation315Fx:
			{
				Lighting.AddLight(npc.Center, 0.4f, 0.36f, 0.2f);
				int num5 = npc.frame.Height;
				if (num5 < 1)
				{
					num5 = 1;
				}
				int num6 = npc.frame.Y / num5;
				if (num6 >= 4 && num6 <= 7)
				{
					Vector2 vector = npc.Bottom + new Vector2(-30f, -8f);
					Vector2 vector2 = new Vector2(60f, 8f);
					if (Main.rand.Next(3) != 0)
					{
						Dust dust = Dust.NewDustPerfect(vector + new Vector2(Main.rand.NextFloat() * vector2.X, Main.rand.NextFloat() * vector2.Y), 6, npc.velocity);
						dust.scale = 0.6f;
						dust.fadeIn = 1.1f;
						dust.noGravity = true;
						dust.noLight = true;
					}
				}
				break;
			}
			case Style26PresentationHitEffect:
				npc.HitEffect(c.Ints[1], c.Floats[0]);
				break;
			case Style26Presentation423Charge:
			{
				int spriteDirection = npc.spriteDirection;
				Vector2 vector4 = npc.Center + Vector2.UnitX * spriteDirection * -20f;
				Dust obj = Main.dust[Dust.NewDust(vector4, 0, 0, 242)];
				Vector2 vector5 = Vector2.UnitY.RotatedByRandom(6.2831854820251465);
				obj.position = vector4 + vector5 * 20f;
				obj.velocity = -vector5 * 2f;
				obj.scale = 0.5f + vector5.X * (float)(-spriteDirection);
				obj.fadeIn = 1f;
				obj.noGravity = true;
				break;
			}
			case Style26Presentation423Burst:
			{
				int spriteDirection = npc.spriteDirection;
				for (int l = 0; l < 20; l++)
				{
					Vector2 vector6 = npc.Center + Vector2.UnitX * spriteDirection * -20f;
					Dust obj2 = Main.dust[Dust.NewDust(vector6, 0, 0, 242)];
					Vector2 vector7 = Vector2.UnitY.RotatedByRandom(6.2831854820251465);
					obj2.position = vector6 + vector7 * 4f;
					obj2.velocity = vector7 * 4f + Vector2.UnitX * Main.rand.NextFloat() * spriteDirection * -5f;
					obj2.scale = 0.5f + vector7.X * (float)(-spriteDirection);
					obj2.fadeIn = 1f;
					obj2.noGravity = true;
				}
				break;
			}
			case Style26Presentation423Run:
			{
				Rectangle hitbox = npc.Hitbox;
				for (int n = 0; n < 2; n++)
				{
					if (Main.rand.Next(3) == 0)
					{
						Dust obj3 = Main.dust[Dust.NewDust(hitbox.TopLeft(), hitbox.Width, hitbox.Height, 242)];
						obj3.velocity = Vector2.Zero;
						obj3.noGravity = true;
						obj3.fadeIn = 1f;
						obj3.scale = 0.5f + Main.rand.NextFloat();
					}
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle26(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style26Service315Shot:
			{
				int attackDamage_ForProjectiles = npc.GetAttackDamage_ForProjectiles(40f, 30f);
				Projectile.NewProjectile(npc.GetSpawnSourceForNPCFromNPCAI(), new Vector2(c.Floats[0], c.Floats[1]), new Vector2(c.Floats[2], c.Floats[3]), 1001, attackDamage_ForProjectiles, 0f, Main.myPlayer, c.Ints[1]);
				break;
			}
			case Style26Service423Shot:
			{
				int attackDamage_ForProjectiles2 = npc.GetAttackDamage_ForProjectiles(50f, 35f);
				Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X + (float)(npc.spriteDirection * -20), npc.Center.Y, npc.spriteDirection * -7, 0f, 575, attackDamage_ForProjectiles2, 0f, Main.myPlayer, npc.target);
				break;
			}
			case Style26ServiceDesert:
			{
				int p = c.Ints[1];
				result.BoolValue = B(p >= 0 && p < Main.player.Length && Main.player[p] != null && Main.player[p].ZoneDesert);
				break;
			}
			case Style26ServiceSandstorm:
			{
				int p = c.Ints[1];
				result.BoolValue = B(p >= 0 && p < Main.player.Length && Main.player[p] != null && Main.player[p].ZoneSandstorm);
				result.FloatValue = Main.windSpeedTarget;
				break;
			}
			case Style26ServicePumpkin:
				result.BoolValue = B(Main.pumpkinMoon);
				break;
			default:
				return;
		}
		handled = true;
	}
}
