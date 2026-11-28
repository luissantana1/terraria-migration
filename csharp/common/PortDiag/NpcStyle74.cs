using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 74 (flying snake / martian drone): the host half of rust/crates/terraria_rs/src/npc/ai_074.rs.
// Presentation ids 7400..7403, service ids 7400..7402; bodies are the pristine aiStyle 74 code, `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle74(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 7400 || id > 7499) return;
		switch (id)
		{
			case 7400:
			{
				npc.position += npc.netOffset;
				int num1106 = Dust.NewDust(npc.position, npc.width, npc.height, 226, 0f, 0f, 100, default(Color), 0.5f);
				Main.dust[num1106].noGravity = true;
				Main.dust[num1106].velocity = npc.velocity / 5f;
				Vector2 spinningpoint2 = new Vector2(-10f, 10f);
				if (npc.spriteDirection == 1)
				{
					spinningpoint2.X *= -1f;
				}
				spinningpoint2 = spinningpoint2.RotatedBy(npc.rotation);
				Main.dust[num1106].position = npc.Center + spinningpoint2;
				npc.position -= npc.netOffset;
				break;
			}
			case 7401:
			{
				int num1108 = c.Ints[1];
				npc.position += npc.netOffset;
				int num1110 = Dust.NewDust(npc.Center - new Vector2(num1108), num1108 * 2, num1108 * 2, 6, npc.velocity.X * 0.5f, npc.velocity.Y * 0.5f, 90, default(Color), 1.5f);
				Main.dust[num1110].noGravity = true;
				Dust dust = Main.dust[num1110];
				dust.velocity *= 0.2f;
				Main.dust[num1110].fadeIn = 1f;
				npc.position -= npc.netOffset;
				break;
			}
			case 7402:
			{
				npc.position += npc.netOffset;
				int num1114 = Dust.NewDust(npc.position, npc.width, npc.height, 226, 0f, 0f, 100, default(Color), 0.5f);
				Main.dust[num1114].noGravity = true;
				Dust dust = Main.dust[num1114];
				dust.velocity *= 2f;
				Main.dust[num1114].velocity = Main.dust[num1114].velocity / 2f + Vector2.Normalize(Main.dust[num1114].position - npc.Center);
				npc.position -= npc.netOffset;
				break;
			}
			case 7403:
			{
				Lighting.AddLight((int)npc.Center.X / 16, (int)npc.Center.Y / 16, 0.2f, 0.7f, 1.1f);
				for (int num1116 = 0; num1116 < 10; num1116++)
				{
					int num1117 = Dust.NewDust(npc.position, npc.width, npc.height, 31, 0f, 0f, 100, default(Color), 1.5f);
					Dust dust = Main.dust[num1117];
					dust.velocity *= 1.4f;
					Main.dust[num1117].position = ((float)Main.rand.NextDouble() * ((float)System.Math.PI * 2f)).ToRotationVector2() * ((float)Main.rand.NextDouble() * 96f) + npc.Center;
				}
				for (int num1118 = 0; num1118 < 40; num1118++)
				{
					int num1119 = Dust.NewDust(npc.position, npc.width, npc.height, 226, 0f, 0f, 100, default(Color), 0.5f);
					Main.dust[num1119].noGravity = true;
					Dust dust = Main.dust[num1119];
					dust.velocity *= 2f;
					Main.dust[num1119].position = ((float)Main.rand.NextDouble() * ((float)System.Math.PI * 2f)).ToRotationVector2() * ((float)Main.rand.NextDouble() * 96f) + npc.Center;
					Main.dust[num1119].velocity = Main.dust[num1119].velocity / 2f + Vector2.Normalize(Main.dust[num1119].position - npc.Center);
					if (Main.rand.Next(2) == 0)
					{
						num1119 = Dust.NewDust(npc.position, npc.width, npc.height, 226, 0f, 0f, 100, default(Color), 0.9f);
						Main.dust[num1119].noGravity = true;
						dust = Main.dust[num1119];
						dust.velocity *= 1.2f;
						Main.dust[num1119].position = ((float)Main.rand.NextDouble() * ((float)System.Math.PI * 2f)).ToRotationVector2() * ((float)Main.rand.NextDouble() * 96f) + npc.Center;
						Main.dust[num1119].velocity = Main.dust[num1119].velocity / 2f + Vector2.Normalize(Main.dust[num1119].position - npc.Center);
					}
					if (Main.rand.Next(4) == 0)
					{
						num1119 = Dust.NewDust(npc.position, npc.width, npc.height, 226, 0f, 0f, 100, default(Color), 0.7f);
						dust = Main.dust[num1119];
						dust.velocity *= 1.2f;
						Main.dust[num1119].position = ((float)Main.rand.NextDouble() * ((float)System.Math.PI * 2f)).ToRotationVector2() * ((float)Main.rand.NextDouble() * 96f) + npc.Center;
						Main.dust[num1119].velocity = Main.dust[num1119].velocity / 2f + Vector2.Normalize(Main.dust[num1119].position - npc.Center);
					}
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle74(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 7400 || id > 7499) return;
		switch (id)
		{
			case 7400:
				result.FloatValue = npc.GetKnockbackMultiplier_ScaledByDifficulty(c.Floats[0]);
				break;
			case 7401:
				result.IntValue = npc.GetAttackDamage_ScaledByDifficulty(c.Floats[0]);
				break;
			case 7402:
				SoundEngine.PlaySound(SoundID.Item14, npc.position);
				npc.life = 0;
				npc.HitEffect();
				npc.active = false;
				break;
			default:
				return;
		}
		handled = true;
	}
}
