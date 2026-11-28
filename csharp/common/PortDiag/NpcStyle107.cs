using System;
using Microsoft.Xna.Framework;
using ReLogic.Utilities;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.Enums;
using Terraria.GameContent.Events;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// NPC AI style 107 (AI_107_ImprovedWalkers), the host side of rust/crates/terraria_rs/src/npc/ai_107.rs (ids 10700..10799).
// Each body is the pristine code for that spot with `this` as `npc`; draws inside run here, in the pristine order.
internal static unsafe partial class NpcBridge
{
	private static LegacySoundStyle Style107Sound(int code)
	{
		switch (code)
		{
			case 0: return SoundID.DD2_OgreAttack;
			case 1: return SoundID.DD2_OgreGroundPound;
			case 2: return SoundID.DD2_OgreSpit;
			case 3: return SoundID.DD2_DrakinShot;
			case 4: return SoundID.DD2_DrakinBreathIn;
			case 5: return SoundID.DD2_JavelinThrowersAttack;
			case 6: return SoundID.DD2_GoblinBomberThrow;
			case 7: return SoundID.DD2_EtherianPortalSpawnEnemy;
			case 8: return SoundID.DD2_KoboldExplosion;
			case 9: return SoundID.DD2_OgreRoar;
			case 10: return SoundID.DD2_GoblinScream;
			case 11: return SoundID.DD2_JavelinThrowersTaunt;
			case 12: return SoundID.DD2_GoblinBomberScream;
			default: return null;
		}
	}

	static partial void PresentationStyle107(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 10700 || id > 10799) return;
		switch (id)
		{
			case 10700:
			{
				LegacySoundStyle style = Style107Sound(c.Ints[1]);
				if (style == null) return;
				SoundEngine.PlayTrackedSound(style, npc.Center);
				break;
			}
			case 10701: // the kobold explosion
			{
				int width = npc.width, height = npc.height;
				for (int k = 0; k < 4; k++)
				{
					int num35 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), width, height, 31, 0f, 0f, 100, default(Color), 1.5f);
					Main.dust[num35].position = npc.Center + Vector2.UnitY.RotatedByRandom(3.1415927410125732) * (float)Main.rand.NextDouble() * width / 2f;
				}
				for (int l = 0; l < 20; l++)
				{
					int num36 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), width, height, 6, 0f, 0f, 200, default(Color), 3.7f);
					Main.dust[num36].position = npc.Center + Vector2.UnitY.RotatedByRandom(3.1415927410125732) * (float)Main.rand.NextDouble() * width / 2f;
					Main.dust[num36].noGravity = true;
					Main.dust[num36].velocity *= 3f;
					num36 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), width, height, 6, 0f, 0f, 100, default(Color), 1.5f);
					Main.dust[num36].position = npc.Center + Vector2.UnitY.RotatedByRandom(3.1415927410125732) * (float)Main.rand.NextDouble() * width / 4f;
					Main.dust[num36].velocity *= 2f;
					Main.dust[num36].noGravity = true;
					Main.dust[num36].fadeIn = 2.5f;
				}
				for (int m = 0; m < 6; m++)
				{
					int num37 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), width, height, 6, 0f, 0f, 0, default(Color), 2.7f);
					Main.dust[num37].position = npc.Center + Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(npc.velocity.ToRotation()) * width / 2f;
					Main.dust[num37].noGravity = true;
					Main.dust[num37].velocity *= 3f;
				}
				for (int n = 0; n < 12; n++)
				{
					int num38 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), width, height, 31, 0f, 0f, 0, default(Color), 1.5f);
					Main.dust[num38].position = npc.Center + Vector2.UnitX.RotatedByRandom(3.1415927410125732).RotatedBy(npc.velocity.ToRotation()) * width / 2f;
					Main.dust[num38].noGravity = true;
					Main.dust[num38].velocity *= 3f;
				}
				for (int num39 = 0; num39 < 5; num39++)
				{
					int num40 = Gore.NewGore(npc.position + new Vector2((float)(width * Main.rand.Next(100)) / 100f, (float)(height * Main.rand.Next(100)) / 100f) - Vector2.One * 10f, default(Vector2), Main.rand.Next(61, 64));
					Main.gore[num40].position = npc.Center + Vector2.UnitY.RotatedByRandom(3.1415927410125732) * (float)Main.rand.NextDouble() * width / 2f;
					Main.gore[num40].velocity *= 0.3f;
					Main.gore[num40].velocity.X += (float)Main.rand.Next(-10, 11) * 0.05f;
					Main.gore[num40].velocity.Y += (float)Main.rand.Next(-10, 11) * 0.05f;
				}
				break;
			}
			case 10702: // kobold fuse dust 213
			{
				Vector2 vector3 = npc.Center + new Vector2(npc.spriteDirection * 12, 0f);
				Dust dust3 = Dust.NewDustDirect(vector3, 1, 1, 213, Main.rand.Next(-2, 3), Main.rand.Next(-2, 3), 100, new Color(255, 255, 255, 0));
				dust3.noGravity = true;
				dust3.fadeIn = dust3.scale + 1f + 0.01f * (float)Main.rand.Next(0, 51);
				dust3.velocity *= 0.3f;
				dust3.velocity.X += (float)(-npc.spriteDirection) * 1.2f;
				dust3.velocity.Y += -3.5f;
				dust3.velocity.X += npc.velocity.X;
				break;
			}
			case 10703: // kobold fuse dust 6
			{
				Vector2 vector3 = npc.Center + new Vector2(npc.spriteDirection * 12, 0f);
				Dust dust4 = Dust.NewDustPerfect(vector3, 6, npc.velocity, 100);
				dust4.noGravity = true;
				dust4.velocity.Y -= 1f + Main.rand.NextFloat();
				dust4.scale = 1.1f;
				dust4.fadeIn = 0.5f;
				dust4.customData = npc;
				break;
			}
			case 10704: // wither beast dust 271
			{
				Dust dust7 = Dust.NewDustDirect(npc.TopLeft, npc.width, npc.height, 271, 0f, -3f, 0, Color.Transparent, 0.6f);
				dust7.velocity.X /= 2f;
				dust7.noGravity = true;
				dust7.fadeIn = 1.5f;
				dust7.position.Y += 4f;
				break;
			}
			case 10705: // wither beast aura dust
			{
				Vector2 vec = new Vector2(c.Floats[0], c.Floats[1]);
				Dust dust8 = Dust.NewDustPerfect(vec, 27, new Vector2(0f, -3f), 0, new Color(255, 255, 255, 127), 1.5f);
				dust8.velocity = npc.DirectionTo(dust8.position) * dust8.velocity.Length();
				dust8.fadeIn = 1.5f;
				break;
			}
			case 10706:
				npc.HealEffect(c.Ints[1]);
				break;
			case 10707: // etherian wyvern light
				DelegateMethods.v3_1 = new Vector3(0.3f, 0.05f, 0.45f) * 1.5f;
				Utils.PlotTileLine(npc.Top, npc.Bottom, npc.width, DelegateMethods.CastLightOpen);
				break;
			case 10708:
			{
				float num43 = npc.Size.Length() / 2f;
				num43 /= 20f;
				Dust dust5 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 236, npc.velocity.X * 1f);
				dust5.scale = 1f;
				dust5.fadeIn = 0.3f;
				dust5.velocity = new Vector2(Main.rand.NextFloatDirection() * 1f, 0f - dust5.velocity.Length()) * 1.25f * num43;
				break;
			}
			case 10709:
			{
				float num46 = npc.Size.Length() / 2f;
				num46 /= 20f;
				Dust dust6 = Dust.NewDustDirect(npc.position + new Vector2(-npc.width / 2, 8f), npc.width + npc.width, npc.height, 27, npc.velocity.X * 1f, 0f, 100);
				dust6.scale = 1.1f;
				dust6.fadeIn = 0.1f;
				dust6.velocity = new Vector2(Main.rand.NextFloatDirection() * 0.1f, 0f - dust6.velocity.Length()) * 1.05f * num46 * Main.rand.NextFloat();
				dust6.velocity.Y *= Utils.GetLerpValue((float)npc.width * 0.75f, 0f, Math.Abs(dust6.position.X - npc.Center.X), clamped: true);
				break;
			}
			case 10710:
				Gore.NewGoreDirect(npc.Left, new Vector2(0f, -3f), Utils.SelectRandom<int>(Main.rand, 971, 972), 0.85f).velocity.X *= 0.8f;
				break;
			case 10711: // type 620 burst (position already carries netOffset)
				for (int i = 0; i < 35; i++)
				{
					Dust dust = Dust.NewDustDirect(npc.position, npc.width, npc.height, 5);
					dust.velocity *= 1f;
					dust.scale = 1f + Main.rand.NextFloat() * 0.5f;
					dust.fadeIn = 1.5f + Main.rand.NextFloat() * 0.5f;
					dust.velocity += npc.velocity * 0.5f;
				}
				break;
			case 10712:
				for (int j = 0; j < 2; j++)
				{
					Dust dust2 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 5);
					dust2.velocity *= 1f;
					dust2.scale = 1f + Main.rand.NextFloat() * 0.5f;
					dust2.fadeIn = 1.5f + Main.rand.NextFloat() * 0.5f;
					dust2.velocity += npc.velocity * 0.3f;
				}
				break;
			case 10713:
				Dust.NewDustDirect(npc.position, npc.width, npc.height, 5, 0f, 0f, 50, default(Color), 1.3f).velocity = Vector2.Zero;
				break;
			case 10714: // portal fade-in dust
			{
				float num51 = npc.Size.Length() / 2f;
				num51 /= 20f;
				Dust dust9 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 27, npc.velocity.X * 1f, 0f, 100);
				dust9.scale = 0.55f;
				dust9.fadeIn = 0.7f;
				dust9.velocity *= 0.1f * num51;
				dust9.velocity += npc.velocity;
				break;
			}
			case 10715: // stuck-teleport dust
			{
				float num56 = npc.Size.Length() / 2f;
				num56 /= 20f;
				Dust dust10 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 27, npc.velocity.X * 1f, 0f, 100);
				dust10.scale = 0.55f;
				dust10.fadeIn = 0.7f;
				dust10.velocity *= 3f * num56;
				dust10.noGravity = true;
				dust10.fadeIn = 1.5f;
				dust10.velocity *= 3f;
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	private static int Style107Damage(NPC npc, int mode, float normal, float expert)
	{
		if (normal == 0f && expert == 0f && mode == 0) return 0;
		return mode == 1 ? npc.GetAttackDamage_ScaledByDifficulty(normal) : npc.GetAttackDamage_ForProjectiles(normal, expert);
	}

	static partial void ServiceStyle107(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 10700 || id > 10799) return;
		switch (id)
		{
			case 10700: // facts
			{
				int type = npc.type;
				int bits = 0;
				if (type >= 0 && type < NPCID.Sets.BelongsToInvasionOldOnesArmy.Length && NPCID.Sets.BelongsToInvasionOldOnesArmy[type]) bits |= 1;
				if (type >= 0 && type < NPCID.Sets.FighterUsesDD2PortalAppearEffect.Length && NPCID.Sets.FighterUsesDD2PortalAppearEffect[type]) bits |= 2;
				if (DD2Event.EnemiesShouldChasePlayers) bits |= 4;
				NPCAimedTarget targetData = npc.GetTargetData();
				if (targetData.Type == NPCTargetType.NPC)
				{
					NPC t = Main.npc[npc.TranslatedTargetIndex];
					if (t.type == 548 && t.dontTakeDamageFromHostiles) bits |= 8;
				}
				int mode = c.Ints[1];
				int dmgA = Style107Damage(npc, mode, c.Floats[0], c.Floats[1]);
				int dmgB = mode == 1 ? 0 : Style107Damage(npc, 0, c.Floats[2], c.Floats[3]);
				result.IntValue = bits | (dmgB << 8);
				result.FloatValue = dmgA;
				break;
			}
			case 10701:
				NPCUtils.TargetClosestOldOnesInvasion(npc, c.Ints[1] != 0);
				break;
			case 10702: // kobold sound slots
			{
				SlotId val;
				switch (c.Ints[1])
				{
					case 0:
						val = SlotId.Invalid;
						npc.localAI[0] = val.ToFloat();
						val = SlotId.Invalid;
						npc.localAI[1] = val.ToFloat();
						break;
					case 1:
						SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[0]))?.Stop();
						SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[1]))?.Stop();
						break;
					case 2:
					{
						SlotId val2 = SlotId.FromFloat(npc.localAI[0]);
						if (!val2.IsValid)
						{
							val = SoundEngine.PlayTrackedSound(SoundID.DD2_KoboldIgnite, npc.Center);
							npc.localAI[0] = val.ToFloat();
						}
						npc.localAI[2]++;
						if (npc.localAI[2] == 30f)
						{
							val = SoundEngine.PlayTrackedSound(SoundID.DD2_KoboldIgniteLoop, npc.Center);
							npc.localAI[0] = val.ToFloat();
							val = SoundEngine.PlayTrackedSound(SoundID.DD2_KoboldScreamChargeLoop, npc.Center);
							npc.localAI[1] = val.ToFloat();
						}
						break;
					}
					case 3:
					{
						ActiveSound activeSound = SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[0]));
						if (activeSound == null)
						{
							val = SoundEngine.PlayTrackedSound(SoundID.DD2_KoboldIgniteLoop, npc.Center);
							npc.localAI[0] = val.ToFloat();
						}
						else
						{
							activeSound.Position = npc.Center;
						}
						ActiveSound activeSound2 = SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[1]));
						if (activeSound2 == null)
						{
							val = SoundEngine.PlayTrackedSound(SoundID.DD2_KoboldScreamChargeLoop, npc.Center);
							npc.localAI[1] = val.ToFloat();
						}
						else
						{
							activeSound2.Position = npc.Center;
						}
						break;
					}
					default:
						return;
				}
				break;
			}
			case 10703: // wither beast
			{
				SlotId val;
				switch (c.Ints[1])
				{
					case 0:
						val = SlotId.Invalid;
						npc.localAI[1] = val.ToFloat();
						break;
					case 1:
					{
						npc.HitSound = SoundID.DD2_WitherBeastCrystalImpact;
						ActiveSound activeSound3 = SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[1]));
						if (activeSound3 == null)
						{
							val = SoundEngine.PlayTrackedSound(SoundID.DD2_WitherBeastAuraPulse, npc.Center);
							npc.localAI[1] = val.ToFloat();
						}
						else
						{
							activeSound3.Position = npc.Center;
						}
						break;
					}
					case 2:
					{
						Player player = Main.player[Main.myPlayer];
						if (!player.dead && player.active && (player.Center - npc.Center).Length() < 400f && !player.creativeGodMode)
						{
							player.AddBuff(195, 3);
						}
						break;
					}
					default:
						return;
				}
				break;
			}
			case 10704:
				npc.HitEffect();
				break;
			default:
				return;
		}
		handled = true;
	}
}
