using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 120 (Empress of Light): the host half of rust/crates/terraria_rs/src/npc/ai_120.rs. Presentation ids
// 12000..12004, services 12000..12003. Bodies are the pristine AI_120_HallowBoss code, `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	private static Action<NPC, Vector2, int, float> _style120MagicEffect;

	private static void Style120MagicEffect(NPC npc, Vector2 spot, int effectType, float progress)
	{
		if (_style120MagicEffect == null)
		{
			MethodInfo method = typeof(NPC).GetMethod("AI_120_HallowBoss_DoMagicEffect", BindingFlags.Instance | BindingFlags.NonPublic);
			_style120MagicEffect = (Action<NPC, Vector2, int, float>)Delegate.CreateDelegate(typeof(Action<NPC, Vector2, int, float>), method);
		}
		_style120MagicEffect(npc, spot, effectType, progress);
	}

	static partial void PresentationStyle120(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 12000 || id > 12099) return;
		switch (id)
		{
			case 12000:
				switch (c.Ints[1])
				{
					case 160: SoundEngine.PlaySound(SoundID.Item160, npc.Center); break;
					case 161: SoundEngine.PlaySound(SoundID.Item161, npc.Center); break;
					case 162: SoundEngine.PlaySound(SoundID.Item162, npc.Center); break;
					case 163: SoundEngine.PlaySound(SoundID.Item163, npc.Center); break;
					case 164: SoundEngine.PlaySound(SoundID.Item164, npc.Center); break;
					case 165: SoundEngine.PlaySound(SoundID.Item165, npc.Center); break;
					default: return;
				}
				break;
			case 12001:
				Style120MagicEffect(npc, new Vector2(c.Floats[0], c.Floats[1]), c.Ints[1], c.Floats[2]);
				break;
			case 12002:
			{
				int num67 = 2;
				for (int m = 0; m < num67; m++)
				{
					float num68 = MathHelper.Lerp(1.3f, 0.7f, npc.Opacity) * Utils.GetLerpValue(0f, 120f, npc.ai[1], clamped: true);
					Color newColor2 = Main.hslToRgb(npc.ai[1] / 180f, 1f, 0.5f);
					int num69 = Dust.NewDust(npc.position, npc.width, npc.height, 267, 0f, 0f, 0, newColor2);
					Main.dust[num69].position = npc.Center + Main.rand.NextVector2Circular((float)npc.width * 3f, (float)npc.height * 3f) + new Vector2(0f, -150f);
					Main.dust[num69].velocity *= Main.rand.NextFloat() * 0.8f;
					Main.dust[num69].noGravity = true;
					Main.dust[num69].fadeIn = 0.6f + Main.rand.NextFloat() * 0.7f * num68;
					Main.dust[num69].velocity += Vector2.UnitY * 3f;
					Main.dust[num69].scale = 0.35f;
					if (num69 != 6000)
					{
						Dust dust2 = Dust.CloneDust(num69);
						dust2.scale /= 2f;
						dust2.fadeIn *= 0.85f;
						dust2.color = new Color(255, 255, 255, 255);
					}
				}
				break;
			}
			case 12003:
			{
				int num18 = 5;
				for (int i = 0; i < num18; i++)
				{
					float num19 = MathHelper.Lerp(1.3f, 0.7f, npc.Opacity);
					Color newColor = Main.hslToRgb(Main.rand.NextFloat(), 1f, 0.5f);
					int num20 = Dust.NewDust(npc.position - npc.Size * 0.5f, npc.width * 2, npc.height * 2, 267, 0f, 0f, 0, newColor);
					Main.dust[num20].position = npc.Center + Main.rand.NextVector2Circular(npc.width, npc.height);
					Main.dust[num20].velocity *= Main.rand.NextFloat() * 0.8f;
					Main.dust[num20].noGravity = true;
					Main.dust[num20].scale = 0.9f + Main.rand.NextFloat() * 1.2f;
					Main.dust[num20].fadeIn = 0.4f + Main.rand.NextFloat() * 1.2f * num19;
					Main.dust[num20].velocity += Vector2.UnitY * -2f;
					Main.dust[num20].scale = 0.35f;
					if (num20 != 6000)
					{
						Dust dust = Dust.CloneDust(num20);
						dust.scale /= 2f;
						dust.fadeIn *= 0.85f;
						dust.color = new Color(255, 255, 255, 255);
					}
				}
				break;
			}
			case 12004:
				Lighting.AddLight(npc.Center, Vector3.One * npc.Opacity);
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle120(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 12000 || id > 12099) return;
		switch (id)
		{
			case 12000:
				result.FloatValue = npc.difficulty;
				result.BoolValue = B(NPC.ShouldEmpressBeEnraged());
				break;
			case 12001:
			{
				// The 873 bolts at every other player in this rotation slot (attacks 2 and 12).
				Vector2 position = new Vector2(c.Floats[0], c.Floats[1]);
				Vector2 velocity = new Vector2(c.Floats[2], c.Floats[3]);
				for (int j = 0; j < 255; j++)
				{
					if (npc.Boss_CanShootExtraAt(j, c.Ints[2], 3, 2400f))
					{
						Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), position, velocity, 873, c.Ints[1], 0f, Main.myPlayer, j, c.Floats[4]);
					}
				}
				break;
			}
			case 12002:
			{
				// Attack 4: the lance sweep at every other player (vector29 carries over between players, as in pristine).
				Vector2 vector29 = new Vector2(c.Floats[0], c.Floats[1]);
				float num86 = c.Floats[2];
				float ai1 = c.Floats[3];
				int num87 = 90;
				for (int num89 = 0; num89 < 255; num89++)
				{
					if (!npc.Boss_CanShootExtraAt(num89, c.Ints[2], 3, 2400f))
					{
						continue;
					}
					Player player2 = Main.player[num89];
					Vector2 center4 = player2.Center;
					if (Vector2.Dot(player2.velocity.SafeNormalize(Vector2.UnitY), vector29) > 0f)
					{
						vector29 *= -1f;
					}
					Vector2 vector33 = center4 + player2.velocity * num87;
					Vector2 vector31 = center4 + vector29 * num86 - player2.velocity * 30f;
					if (vector31.Distance(center4) < num86)
					{
						Vector2 vector34 = center4 - vector31;
						if (vector34 == Vector2.Zero)
						{
							vector34 = vector29;
						}
						vector31 = center4 - Vector2.Normalize(vector34) * num86;
					}
					Vector2 v4 = vector33 - vector31;
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vector31, Vector2.Zero, 919, c.Ints[1], 0f, Main.myPlayer, v4.ToRotation(), ai1 / 100f);
				}
				break;
			}
			case 12003:
			{
				// Attack 11: the chasing lances at every other player.
				float ai1 = c.Floats[0];
				for (int l = 0; l < 255; l++)
				{
					if (!npc.Boss_CanShootExtraAt(l, c.Ints[2], 3, 2400f))
					{
						continue;
					}
					Player player = Main.player[l];
					Vector2 v = -player.velocity;
					v = v.SafeNormalize(-Vector2.UnitY);
					float num60 = 100f;
					Vector2 center2 = player.Center;
					int num61 = 90;
					Vector2 vector16 = center2 + player.velocity * num61;
					Vector2 vector14 = center2 + v * num60;
					if (vector14.Distance(center2) < num60)
					{
						Vector2 vector17 = center2 - vector14;
						if (vector17 == Vector2.Zero)
						{
							vector17 = v;
						}
						vector14 = center2 - Vector2.Normalize(vector17) * num60;
					}
					Vector2 v2 = vector16 - vector14;
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vector14, Vector2.Zero, 919, c.Ints[1], 0f, Main.myPlayer, v2.ToRotation(), ai1 / 100f);
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
