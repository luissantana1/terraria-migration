using System;
using Microsoft.Xna.Framework;
using ReLogic.Utilities;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// NPC AI style 108 (AI_108_DivingFlyer): the host half of rust/crates/terraria_rs/src/npc/ai_108.rs. Presentation ids
// 10800..10806 and service ids 10800..10802. Each body is the pristine code for that spot with `this` as `npc`; the
// Main.rand draws inside them happen here, in the pristine order.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle108(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 10800 || id > 10899) return;
		SlotId val;
		switch (id)
		{
			case 10800: // portal spawn sound
				SoundEngine.PlayTrackedSound(SoundID.DD2_EtherianPortalSpawnEnemy, npc.Center);
				break;
			case 10801: // spawn dust loop
			{
				int num17 = c.Ints[1];
				int maxValue = c.Ints[2];
				float num18 = npc.Size.Length() / 2f;
				num18 /= 20f;
				for (int i = 0; i < num17; i++)
				{
					if (Main.rand.Next(maxValue) == 0)
					{
						Dust dust = Dust.NewDustDirect(npc.position, npc.width, npc.height, 27, npc.velocity.X * 1f, 0f, 100);
						dust.scale = 0.55f;
						dust.fadeIn = 0.7f;
						dust.velocity *= 0.1f * num18;
						dust.velocity += npc.velocity;
					}
				}
				break;
			}
			case 10802: // dive sounds
				if (npc.type == 558 || npc.type == 559 || npc.type == 560)
				{
					val = SoundEngine.PlayTrackedSound(SoundID.DD2_WyvernDiveDown, npc.Center);
					npc.localAI[1] = val.ToFloat();
					if (Main.rand.Next(5) == 0)
					{
						val = SoundEngine.PlayTrackedSound(SoundID.DD2_WyvernScream, npc.Center);
						npc.localAI[2] = val.ToFloat();
					}
				}
				else if (npc.type == 574 || npc.type == 575)
				{
					val = SoundEngine.PlayTrackedSound(SoundID.DD2_KoboldFlyerChargeScream, npc.Center);
					npc.localAI[1] = val.ToFloat();
					SoundEngine.PlayTrackedSound(SoundID.DD2_KoboldIgnite, npc.Center);
				}
				break;
			case 10803: // kobold ignite loop
			{
				ActiveSound activeSound = SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[2]));
				if (activeSound == null)
				{
					val = SoundEngine.PlayTrackedSound(SoundID.DD2_KoboldIgniteLoop, npc.Center);
					npc.localAI[2] = val.ToFloat();
				}
				else
				{
					activeSound.Position = npc.Center;
				}
				break;
			}
			case 10804: // tracked-sound bookkeeping
			{
				ActiveSound activeSound2 = SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[1]));
				if (activeSound2 != null)
				{
					activeSound2.Position = npc.Center;
				}
				else
				{
					val = SlotId.Invalid;
					npc.localAI[1] = val.ToFloat();
				}
				if (npc.type == 558 || npc.type == 559 || npc.type == 560)
				{
					activeSound2 = SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[2]));
					if (activeSound2 != null)
					{
						activeSound2.Position = npc.Center;
					}
					else
					{
						val = SlotId.Invalid;
						npc.localAI[2] = val.ToFloat();
					}
				}
				break;
			}
			case 10805: // kobold explosion
			{
				Vector2 position = npc.position;
				int width = npc.width, height = npc.height;
				for (int k = 0; k < 4; k++)
				{
					int num23 = Dust.NewDust(new Vector2(position.X, position.Y), width, height, 31, 0f, 0f, 100, default, 1.5f);
					Main.dust[num23].position = npc.Center + Vector2.UnitY.RotatedByRandom(3.1415927410125732) * (float)Main.rand.NextDouble() * width / 2f;
				}
				for (int l = 0; l < 20; l++)
				{
					int num24 = Dust.NewDust(new Vector2(position.X, position.Y), width, height, 6, 0f, 0f, 200, default, 3.7f);
					Main.dust[num24].position = npc.Center + Vector2.UnitY.RotatedByRandom(3.1415927410125732) * (float)Main.rand.NextDouble() * width / 2f;
					Main.dust[num24].noGravity = true;
					Main.dust[num24].velocity *= 3f;
					num24 = Dust.NewDust(new Vector2(position.X, position.Y), width, height, 6, 0f, 0f, 100, default, 1.5f);
					Main.dust[num24].position = npc.Center + Vector2.UnitY.RotatedByRandom(3.1415927410125732) * (float)Main.rand.NextDouble() * width / 4f;
					Main.dust[num24].velocity *= 2f;
					Main.dust[num24].noGravity = true;
					Main.dust[num24].fadeIn = 2.5f;
				}
				for (int m = 0; m < 6; m++)
				{
					int num25 = Dust.NewDust(new Vector2(position.X, position.Y), width, height, 6, 0f, 0f, 0, default, 2.7f);
					Main.dust[num25].position = npc.Center + Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(npc.velocity.ToRotation()) * width / 2f;
					Main.dust[num25].noGravity = true;
					Main.dust[num25].velocity *= 3f;
				}
				for (int n = 0; n < 12; n++)
				{
					int num26 = Dust.NewDust(new Vector2(position.X, position.Y), width, height, 31, 0f, 0f, 0, default, 1.5f);
					Main.dust[num26].position = npc.Center + Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(npc.velocity.ToRotation()) * width / 2f;
					Main.dust[num26].noGravity = true;
					Main.dust[num26].velocity *= 3f;
				}
				for (int num27 = 0; num27 < 5; num27++)
				{
					int num28 = Gore.NewGore(position + new Vector2((float)(width * Main.rand.Next(100)) / 100f, (float)(height * Main.rand.Next(100)) / 100f) - Vector2.One * 10f, default, Main.rand.Next(61, 64));
					Main.gore[num28].position = npc.Center + Vector2.UnitY.RotatedByRandom(3.1415927410125732) * (float)Main.rand.NextDouble() * width / 2f;
					Main.gore[num28].velocity *= 0.3f;
					Main.gore[num28].velocity.X += (float)Main.rand.Next(-10, 11) * 0.05f;
					Main.gore[num28].velocity.Y += (float)Main.rand.Next(-10, 11) * 0.05f;
				}
				break;
			}
			case 10806: // explode and die
				SoundEngine.PlaySound(SoundID.Item14, npc.position);
				npc.life = 0;
				npc.HitEffect();
				npc.active = false;
				InvalidateContext();
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle108(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 10800: // TargetClosestOldOnesInvasion + GetTargetData().Center
			{
				NPCUtils.TargetClosestOldOnesInvasion(npc);
				NPCAimedTarget targetData = npc.GetTargetData();
				Vector2 center = targetData.Center;
				result.FloatValue = center.X;
				result.IntValue = BitConverter.SingleToInt32Bits(center.Y);
				break;
			}
			case 10801:
				result.FloatValue = npc.GetKnockbackMultiplier_ScaledByDifficulty(c.Floats[0]);
				break;
			case 10802:
				result.IntValue = npc.GetAttackDamage_ScaledByDifficulty(c.Floats[0]);
				break;
			default:
				return;
		}
		handled = true;
	}
}
