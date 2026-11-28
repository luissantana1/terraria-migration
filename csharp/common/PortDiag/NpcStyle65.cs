using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 65 (butterflies): the host half of rust/crates/terraria_rs/src/npc/ai_065.rs. Presentation ids
// 6500..6503, services 6500..6501. Bodies are the pristine AI_065_Butterflies code, `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle65(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 6500 || id > 6599) return;
		switch (id)
		{
			case 6500:
			{
				Vector3 rgb = Main.hslToRgb(Main.GlobalTimeWrappedHourly * 0.33f % 1f, 1f, 0.5f).ToVector3() * 0.3f;
				rgb += Vector3.One * 0.1f;
				Lighting.AddLight(npc.Center, rgb);
				break;
			}
			case 6501:
			{
				float num6 = MathHelper.Lerp(0.9f, 0.6f, npc.Opacity);
				Color newColor = Main.hslToRgb(Main.GlobalTimeWrappedHourly * 0.3f % 1f, 1f, 0.5f) * 0.5f;
				int num7 = Dust.NewDust(npc.position, npc.width, npc.height, 267, 0f, 0f, 0, newColor);
				Main.dust[num7].position = npc.Center + Main.rand.NextVector2Circular(npc.width, npc.height);
				Main.dust[num7].velocity *= Main.rand.NextFloat() * 0.8f;
				Main.dust[num7].velocity += npc.velocity * 0.6f;
				Main.dust[num7].noGravity = true;
				Main.dust[num7].fadeIn = 0.6f + Main.rand.NextFloat() * 0.7f * num6;
				Main.dust[num7].scale = 0.35f;
				if (num7 != 6000)
				{
					Dust dust = Dust.CloneDust(num7);
					dust.scale /= 2f;
					dust.fadeIn *= 0.85f;
					dust.color = new Color(255, 255, 255, 255) * 0.5f;
				}
				break;
			}
			case 6502:
				Lighting.AddLight(c.Ints[1], c.Ints[2], c.Floats[0], c.Floats[1], c.Floats[2]);
				break;
			case 6503:
			{
				int num34 = Dust.NewDust(npc.position, npc.width, npc.height, 6, 0f, 0f, 254);
				Main.dust[num34].velocity *= 0f;
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle65(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 6500 || id > 6599) return;
		switch (id)
		{
			case 6500:
				result.BoolValue = B(npc.target >= 0 && npc.target < Main.player.Length && Main.player[npc.target].ZoneHallow);
				break;
			case 6501:
			{
				float num33 = 0f;
				Vector2 zero = Vector2.Zero;
				for (int l = 0; l < Main.maxNPCs; l++)
				{
					NPC nPC = Main.npc[l];
					if (nPC.active && nPC.damage > 0 && !nPC.friendly && nPC.Hitbox.Distance(npc.Center) <= 100f)
					{
						num33++;
						zero += npc.DirectionFrom(nPC.Center);
					}
				}
				if (num33 > 0f)
				{
					zero /= num33;
					zero *= 2f;
					npc.velocity += zero;
					if (npc.velocity.Length() > 16f)
					{
						npc.velocity = npc.velocity.SafeNormalize(Vector2.Zero) * 16f;
					}
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
