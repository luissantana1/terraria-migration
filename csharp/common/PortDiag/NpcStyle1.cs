using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.Events;
using Terraria.ID;
using Terraria.Localization;

namespace Terraria.PortDiag;

// NPC AI style 1 (slimes): the host half of rust/crates/terraria_rs/src/npc/ai_001.rs. Presentation ids 100..115 and
// service ids 100..112 (the style 1 block of npc.rs). Every body below is the pristine NPC.AI_001_Slimes code for that
// spot, with `this` as `npc`; the Main.rand draws inside them happen here, in the pristine order.
internal static unsafe partial class NpcBridge
{
	private static FieldInfo _style1Gravity;
	private static Func<NPC, bool, int> _style1GenerateItem;

	private static float Style1Gravity()
	{
		if (_style1Gravity == null) _style1Gravity = typeof(NPC).GetField("gravity", BindingFlags.Static | BindingFlags.NonPublic);
		return (float)_style1Gravity.GetValue(null);
	}

	private static int Style1GenerateItemInsideBody(NPC npc, bool isBallooned)
	{
		if (_style1GenerateItem == null)
		{
			MethodInfo method = typeof(NPC).GetMethod("AI_001_Slimes_GenerateItemInsideBody", BindingFlags.Instance | BindingFlags.NonPublic);
			_style1GenerateItem = (Func<NPC, bool, int>)Delegate.CreateDelegate(typeof(Func<NPC, bool, int>), method);
		}
		return _style1GenerateItem(npc, isBallooned);
	}

	private static string Style1NameKey(int item)
	{
		switch (item)
		{
			case 364: return "CobaltSlime";
			case 1104: return "PalladiumSlime";
			case 365: return "MythrilSlime";
			case 1105: return "OrichalcumSlime";
			case 366: return "AdamantiteSlime";
			case 1106: return "TitaniumSlime";
			case 2: return "DirtSlime";
			case 9: return "WoodSlime";
			case 3: return "StoneSlime";
			case 751: return "CloudSlime";
			case 150: return "WebSlime";
			case 3086: return "GraniteSlime";
			case 3081: return "MarbleSlime";
			case 147: return "SpikeSlime";
			case 8: return "TorchSlime";
			case 5395: return "PooSlime";
			case 1124: return "HiveSlime";
			case 1125: return "HoneySlime";
			case 314: return "HerbSlime";
			case 3736: case 3737: case 3738: return "BalloonSlime";
			case 1345: return "ConfettiSlime";
			case 1103: return "SlushSlime";
			case 593: return "SnowSlime";
			case 3347: return "FossilSlime";
			case 29: return "HeartSlime";
			case 3609: return "ConveyorSlime";
			case 174: return "HellSlime";
			default: return null;
		}
	}

	private static bool Style1SetName(NPC npc, int item)
	{
		string key = Style1NameKey(item);
		if (key == null) return false;
		npc.GivenName = Language.GetTextValue("SpecialNPCName." + key);
		return true;
	}

	private static bool Style1AnyLifeCrystalSlimes()
	{
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			if (Main.npc[i].active && Main.npc[i].type == 1 && Main.npc[i].ai[1] == 29f) return true;
		}
		return false;
	}

	static partial void PresentationStyle1(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 100 || id > 199) return;
		switch (id)
		{
			case 100: // type 1, ai[1] == 75
			{
				float num = 0.3f;
				Lighting.AddLight((int)(npc.Center.X / 16f), (int)(npc.Center.Y / 16f), 0.8f * num, 0.7f * num, 0.1f * num);
				if (c.Ints[1] != 0)
				{
					Dust dust = Dust.NewDustPerfect(npc.Center + new Vector2(0f, (float)npc.height * 0.2f) + Main.rand.NextVector2CircularEdge(npc.width, (float)npc.height * 0.6f) * (0.3f + Main.rand.NextFloat() * 0.5f), 228, new Vector2(0f, (0f - Main.rand.NextFloat()) * 0.3f - 1.5f), 127);
					dust.scale = 0.5f;
					dust.fadeIn = 1.1f;
					dust.noGravity = true;
					dust.noLight = true;
				}
				break;
			}
			case 101: // item slime name
				if (!Style1SetName(npc, c.Ints[1])) return;
				break;
			case 102: // ore slime light + name
				Lighting.AddLight(npc.position, (float)(int)npc.color.R / 500f, (float)(int)npc.color.G / 500f, (float)(int)npc.color.B / 500f);
				if (!Style1SetName(npc, c.Ints[1])) return;
				break;
			case 103: // herb slime
				if (c.Ints[1] != 0) Dust.NewDust(npc.position, npc.width, npc.height, 41, 0f, 0f, 250, default(Color), 0.8f);
				Lighting.AddLight((int)(npc.Center.X / 16f), (int)(npc.Center.Y / 16f), 0.4f, 0.9f, 1f);
				break;
			case 104: // confetti slime dust
			{
				int num18 = Main.rand.Next(139, 143);
				int num19 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, num18, 0f, -10f, 0, default(Color), 1.2f);
				Main.dust[num19].scale *= 1f + (float)Main.rand.Next(-30, 31) * 0.01f;
				Main.dust[num19].velocity.X += (float)Main.rand.Next(-50, 51) * 0.05f;
				break;
			}
			case 105: // confetti slime gore
			{
				int num20 = Main.rand.Next(276, 283);
				int num21 = Gore.NewGore(npc.position, new Vector2(0f, -10f), num20);
				Main.gore[num21].scale *= 1f + (float)Main.rand.Next(-20, 21) * 0.01f;
				Main.gore[num21].velocity.X += (float)Main.rand.Next(-50, 51) * 0.05f;
				break;
			}
			case 106: // slush / snow slime dust
			{
				npc.position += npc.netOffset;
				Dust dust2 = Dust.NewDustDirect(new Vector2(npc.position.X - 2f, npc.position.Y - 2f), npc.width + 4, npc.height + 4, 135, npc.velocity.X * 0.4f, npc.velocity.Y * 0.4f, 100, default(Color), 2.5f);
				dust2.noGravity = true;
				dust2.velocity *= 1.8f;
				dust2.velocity.Y -= 0.75f;
				if (Main.rand.Next(4) == 0)
				{
					dust2.noGravity = false;
					dust2.scale *= 0.5f;
				}
				npc.position -= npc.netOffset;
				break;
			}
			case 107: // hell slime dusts
			{
				npc.position += npc.netOffset;
				int num23 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 6, npc.velocity.X * 0.2f, npc.velocity.Y * 0.2f, 100, default(Color), 1.7f);
				Main.dust[num23].scale *= 0.6f;
				Main.dust[num23].velocity *= 2f;
				Main.dust[num23].velocity.Y -= 2f;
				npc.position -= npc.netOffset;
				num23 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 31, 0f, 0f, 50);
				Main.dust[num23].scale = 0.1f + (float)Main.rand.Next(5) * 0.1f;
				Main.dust[num23].fadeIn = 1.5f + (float)Main.rand.Next(5) * 0.1f;
				Main.dust[num23].velocity.Y -= 5f;
				Main.dust[num23].noGravity = true;
				break;
			}
			case 108: // poo slime fly
			{
				Vector2 vector = Main.rand.NextVector2FromRectangle(npc.Hitbox);
				ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, ParticleOrchestraType.PooFly, new ParticleOrchestraSettings
				{
					PositionInWorld = vector + npc.velocity * -1f
				});
				break;
			}
			case 109: // type 59 lava slime
			{
				npc.position += npc.netOffset;
				Lighting.AddLight((int)((npc.position.X + (float)(npc.width / 2)) / 16f), (int)((npc.position.Y + (float)(npc.height / 2)) / 16f), 1f, 0.3f, 0.1f);
				int num52 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 6, npc.velocity.X * 0.2f, npc.velocity.Y * 0.2f, 100, default(Color), 1.7f);
				Main.dust[num52].noGravity = true;
				npc.position -= npc.netOffset;
				break;
			}
			case 110: // type 81
			{
				npc.position += npc.netOffset;
				int num27 = Dust.NewDust(npc.position, npc.width, npc.height, 14, 0f, 0f, npc.alpha, npc.color);
				Main.dust[num27].velocity *= 0.3f;
				npc.position -= npc.netOffset;
				break;
			}
			case 111: // type 147
			{
				npc.position += npc.netOffset;
				int num28 = Dust.NewDust(npc.position, npc.width, npc.height, 76);
				Main.dust[num28].noGravity = true;
				Main.dust[num28].velocity *= 0.1f;
				npc.position -= npc.netOffset;
				break;
			}
			case 112: // type 667
			{
				Color color2 = new Color(204, 181, 72, 255);
				Lighting.AddLight((int)(npc.Center.X / 16f), (int)(npc.Center.Y / 16f), (float)(int)color2.R / 255f * 1.1f, (float)(int)color2.G / 255f * 1.1f, (float)(int)color2.B / 255f * 1.1f);
				if (c.Ints[1] != 0)
				{
					int num29 = 8;
					Vector2 vector2 = npc.position + new Vector2(-num29, -num29);
					int num30 = npc.width + num29 * 2;
					int num31 = npc.height + num29 * 2;
					npc.position += npc.netOffset;
					int num32 = Dust.NewDust(vector2, num30, num31, 246);
					Main.dust[num32].noGravity = true;
					Main.dust[num32].noLightEmittance = true;
					Main.dust[num32].velocity *= 0.2f;
					Main.dust[num32].scale = 1.5f;
					npc.position -= npc.netOffset;
				}
				break;
			}
			case 113: // type 676
			{
				Lighting.AddLight(npc.Center, 23);
				if (c.Ints[1] != 0)
				{
					Dust dust4 = Dust.NewDustPerfect(Main.rand.NextVector2FromRectangle(npc.Hitbox), 306);
					dust4.noGravity = true;
					dust4.noLightEmittance = true;
					dust4.alpha = 127;
					dust4.color = Main.hslToRgb(((float)Main.timeForVisualEffects / 300f + Main.rand.NextFloat() * 0.1f) % 1f, 1f, 0.65f);
					dust4.color.A = 0;
					dust4.velocity = dust4.position - npc.Center;
					dust4.velocity *= 0.1f;
					dust4.velocity.X *= 0.25f;
					if (dust4.velocity.Y > 0f)
					{
						dust4.velocity.Y *= -1f;
					}
					dust4.scale = Main.rand.NextFloat() * 0.3f + 0.5f;
					dust4.fadeIn = 0.9f;
					dust4.position += npc.netOffset;
				}
				break;
			}
			case 114: // type 184
			{
				npc.position += npc.netOffset;
				int num33 = Dust.NewDust(npc.position - npc.velocity, npc.width, npc.height, 76);
				Main.dust[num33].noGravity = true;
				Main.dust[num33].velocity *= 0.15f;
				npc.position -= npc.netOffset;
				break;
			}
			case 115: // type 244 rainbow slime
			{
				float num24 = (float)Main.DiscoR / 255f;
				float num25 = (float)Main.DiscoG / 255f;
				float num26 = (float)Main.DiscoB / 255f;
				num24 *= 1f;
				num25 *= 1f;
				num26 *= 1f;
				Lighting.AddLight((int)((npc.position.X + (float)(npc.width / 2)) / 16f), (int)((npc.position.Y + (float)(npc.height / 2)) / 16f), num24, num25, num26);
				npc.AI_001_SetRainbowSlimeColor();
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle1(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 100 || id > 199) return;
		switch (id)
		{
			case 100: Style1ItemRoll(npc); break;
			case 101: // type 1 paint tint
			{
				bool flag = false;
				for (int j = (int)(npc.Left.X / 16f); (float)j <= npc.Right.X / 16f; j++)
				{
					int num10 = (int)((npc.Bottom.Y + 1f) / 16f);
					if (WorldGen.SolidTile3(j, num10) && Main.tile[j, num10].color() > 0 && Main.tile[j, num10].color() != 30)
					{
						Color color = WorldGen.paintColor(Main.tile[j, num10].color());
						npc.color = new Color((npc.color.R * 19 + color.R) / 20, (npc.color.G * 19 + color.G) / 20, (npc.color.B * 19 + color.B) / 20, (npc.color.A * 19 + 100) / 20);
						flag = true;
					}
				}
				result.IntValue = (flag ? 1 : 0) | (Main.slimeRain ? 2 : 0);
				break;
			}
			case 102: // ore slime: buff immunities, then the above-the-player check
			{
				npc.buffImmune[70] = false;
				npc.buffImmune[397] = false;
				npc.buffImmune[395] = false;
				npc.buffImmune[20] = false;
				Player player = Main.player[npc.target];
				result.BoolValue = B(npc.Bottom.Y < player.Top.Y && npc.Right.X >= player.Left.X && npc.Left.X <= player.Right.X && Collision.CanHitWithCheck(npc, player, DelegateMethods.NotSolidOrPlatforms));
				result.FloatValue = Style1Gravity();
				break;
			}
			case 103: // web slime
			{
				int num12 = c.Ints[1], num13 = c.Ints[2];
				if (!Main.tile[num12, num13].active())
				{
					WorldGen.PlaceTile(num12, num13, 51, mute: true);
					if (Main.netMode == 2) NetMessage.SendTileSquare(-1, num12, num13);
				}
				break;
			}
			case 104: // hive slime bee
			{
				int num14 = Main.rand.Next(210, 212);
				int num15 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X, (int)npc.Center.Y, num14);
				Main.npc[num15].CanBeReplacedByOtherNPCs = true;
				Main.npc[num15].velocity *= 0f;
				// Entity.velocity is a property in this tree: component writes go through a copy, as the rewriter does.
				Vector2 bee = Main.npc[num15].velocity;
				bee.Y = -1f;
				Main.npc[num15].velocity = bee;
				bee = Main.npc[num15].velocity;
				bee.X = (float)Main.rand.Next(-20, 21) * 0.1f;
				Main.npc[num15].velocity = bee;
				bee = Main.npc[num15].velocity;
				bee.Normalize();
				Main.npc[num15].velocity = bee;
				Main.npc[num15].velocity *= 3f;
				Main.npc[num15].localAI[0] = 60f;
				Main.npc[num15].ai[1] = 60f;
				Main.npc[num15].netUpdate = true;
				InvalidateContext();
				break;
			}
			case 105: // herb slime planting
			{
				int num16 = c.Ints[1], num17 = c.Ints[2];
				if (WorldGen.InWorld(num16, num17) && !Main.tile[num16, num17].active())
				{
					WorldGen.PlaceSuitableHerbHere(num16, num17 + 1);
					if (Main.tile[num16, num17].active())
					{
						npc.localAI[3]++;
						if (Main.netMode == 2) NetMessage.SendTileSquare(-1, num16, num17);
					}
				}
				break;
			}
			case 106: // torch slime
				npc.AddBuff(24, 216000);
				npc.buffImmune[323] = true;
				npc.buffImmune[44] = true;
				npc.buffImmune[324] = true;
				npc.buffImmune[39] = true;
				break;
			case 108: result.IntValue = npc.GetAttackDamage_ForProjectiles_MultiLerp(c.Floats[0], c.Floats[1], c.Floats[2]); break;
			case 109: result.BoolValue = B(Main.slimeRain); break;
			case 110: result.FloatValue = Style1Gravity(); break;
			case 111:
			{
				int index = c.Ints[1];
				if (index < 0 || index >= Main.player.Length) return;
				result.BoolValue = B(Collision.CanHit(npc, Main.player[index]));
				break;
			}
			case 112: // dart odds of ai[1] == 539
			{
				int num11 = 300;
				if (Main.noTrapsWorld) num11 -= 120;
				if (Main.getGoodWorld) num11 -= 120;
				result.IntValue = num11;
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	// The SlimeCanContainItems block with ai[1] == 0 (netMode != 1, value > 0), verbatim.
	private static void Style1ItemRoll(NPC npc)
	{
		npc.ai[1] = -1f;
		int maxValue = 20;
		int maxValue2 = 40;
		int num2 = 1;
		if (WorldGen.Skyblock.lowTiles)
		{
			maxValue2 = 20;
			num2 += 4;
			maxValue = 15;
			if (npc.netID == -6) num2 += 5;
		}
		else if (npc.netID == -6)
		{
			num2 += 4;
		}
		if (Main.slimeRain) num2 += 2;
		for (int i = 0; i < num2; i++)
		{
			if (npc.ai[1] != -1f) break;
			if (npc.type == 59)
			{
				if (Main.remixWorld && Main.rand.Next(maxValue) == 0)
				{
					int num3 = Style1GenerateItemInsideBody(npc, npc.ai[0] == -999f);
					npc.ai[1] = num3;
				}
				else if (WorldGen.Skyblock.noHellstone && NPC.downedBoss3 && Main.rand.Next(15) == 0)
				{
					npc.ai[1] = 174f;
				}
			}
			else if ((double)(npc.position.Y / 16f) > Main.worldSurface && (npc.type == 147 || npc.type == 184))
			{
				if (WorldGen.Skyblock.lowTiles)
				{
					if (Main.rand.Next(maxValue2) == 0) npc.ai[1] = Main.rand.Next(2) == 0 ? 1103f : 593f;
				}
				else if (Main.rand.Next(maxValue2) == 0)
				{
					npc.ai[1] = Main.rand.Next(2) == 0 ? 1103f : 593f;
				}
			}
			else if (npc.type == 537)
			{
				if (WorldGen.Skyblock.noFossils && Main.rand.Next(5) == 0) npc.ai[1] = 3347f;
			}
			else
			{
				if (npc.type != 1 || npc.netID == -5 || npc.netID == -4) continue;
				int num4 = 500;
				if (Main.noTrapsWorld) num4 = 20;
				else if (Main.getGoodWorld) num4 = 100;
				else if ((double)npc.Center.Y < Main.worldSurface * 16.0) num4 = -1;
				if (WorldGen.isThisInTheRockLayer((int)(npc.position.Y / 16f)) && (WorldGen.Skyblock.noLifeCrystals || WorldGen.Skyblock.lowTiles) && !Style1AnyLifeCrystalSlimes() && Main.rand.Next(200) == 0)
				{
					npc.ai[1] = 29f;
				}
				else if (WorldGen.Skyblock.lowTiles && (double)(npc.position.Y / 16f) > Main.worldSurface && Main.rand.Next(1000) == 0)
				{
					npc.ai[1] = Item.GetRandomVoiceItem();
				}
				else if (BirthdayParty.GenuineParty && (double)npc.Center.Y < Main.worldSurface * 16.0)
				{
					if (Main.rand.Next(2) == 0) npc.ai[1] = Main.rand.Next(3736, 3739);
					else npc.ai[1] = 1345f;
				}
				else if (npc.netID == -10 && Main.rand.Next(20) == 0)
				{
					int num5 = ((!Main.notTheBeesWorld) ? Main.rand.Next(3) : Main.rand.Next(4));
					npc.ai[1] = num5 switch
					{
						1 => 1125,
						2 => 314,
						3 => 5395,
						_ => 1124,
					};
				}
				else if (Main.rand.Next(maxValue) == 0)
				{
					int num6 = Style1GenerateItemInsideBody(npc, npc.ai[0] == -999f);
					npc.ai[1] = num6;
				}
				else if (Main.rand.Next(maxValue2) == 0)
				{
					if ((double)(npc.position.Y / 16f) <= Main.worldSurface)
					{
						if (WorldGen.Skyblock.lowTiles && (Main.moonPhase == 0 || Main.rand.Next(2) == 0))
						{
							if (Main.rand.Next(2) == 0)
							{
								if (Main.rand.Next(50) == 0) npc.ai[1] = 194f;
								else if (Main.rand.Next(10) == 0) npc.ai[1] = 195f;
								else npc.ai[1] = 62f;
							}
							else
							{
								npc.ai[1] = 27f;
							}
						}
						else
						{
							npc.ai[1] = 751f;
						}
					}
					else if (!WorldGen.isThisInTheRockLayer((int)(npc.position.Y / 16f)))
					{
						int num7 = Main.rand.Next(3) switch
						{
							1 => 3,
							2 => 9,
							_ => 2,
						};
						npc.ai[1] = num7;
					}
					else if (Main.rand.Next(10) == 0)
					{
						npc.ai[1] = 3609f;
					}
					else if (WorldGen.Skyblock.lowTiles && Main.hardMode && Main.rand.Next(2) == 0)
					{
						int num8 = Main.rand.Next(6) switch
						{
							1 => 1104,
							2 => 365,
							3 => 1105,
							4 => 366,
							5 => 1106,
							_ => 364,
						};
						npc.ai[1] = num8;
					}
					else
					{
						int num9 = Main.rand.Next(4) switch
						{
							1 => 150,
							2 => 3086,
							3 => 3081,
							_ => 3,
						};
						npc.ai[1] = num9;
					}
				}
				else if (num4 > 0 && Main.rand.Next(num4) == 0)
				{
					npc.ai[1] = 539f;
				}
				else if (Main.getGoodWorld && (double)(npc.position.Y / 16f) > Main.worldSurface && Main.rand.Next(num4) == 0)
				{
					npc.ai[1] = 147f;
				}
				else if (i == 0 && Main.remixWorld && npc.ai[0] != -999f && Main.rand.Next(3) == 0)
				{
					npc.ai[1] = 75f;
				}
				else if (Main.vampireSeed && !Main.remixWorld && Main.rand.Next(13) == 0 && (double)(npc.position.Y / 16f) > Main.worldSurface)
				{
					npc.ai[1] = 9f;
				}
			}
		}
		npc.netUpdate = true;
	}
}
