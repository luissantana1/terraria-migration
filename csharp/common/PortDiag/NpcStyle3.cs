using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent.Achievements;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 3 (fighters): the host half of rust/crates/terraria_rs/src/npc/ai_003.rs and ai_003/*.rs. Presentation
// ids 300..313 and service ids 300..320 (the style 3 block of npc.rs). Every body below is the pristine
// NPC.AI_003_Fighters code (NPC.cs 56495..60992) for that spot, with `this` as `npc`; the Main.rand draws inside them
// happen here, in the pristine order.
internal static unsafe partial class NpcBridge
{
	private const int Style3PresentationGnomeDust = 300, Style3Presentation586 = 301, Style3Presentation480Charge = 302, Style3Presentation480GazeFx = 303,
		Style3Presentation471Dust = 304, Style3Presentation415Dust = 305, Style3Presentation428Dust = 306, Style3Presentation427Dust = 307,
		Style3Presentation590 = 308, Style3Presentation591 = 309, Style3Presentation120Teleport = 310, Style3PresentationLight = 311,
		Style3Presentation425Dust = 312, Style3Presentation426Dust = 313;

	private const int Style3ServiceWind = 300, Style3ServiceGnomePlace = 301, Style3ServicePeerLocalAi = 302, Style3Service383Spawn = 303,
		Style3ServiceKnockback = 304, Style3Service480Gaze = 305, Style3ServiceTransform = 306, Style3ServiceNotDiscouraged = 307,
		Style3Service463Burst = 308, Style3Service460Knockback = 309, Style3ServiceGravity = 310, Style3ServiceSeparate = 311,
		Style3Service425Burst = 312, Style3ServiceAttackDamage = 313, Style3ServiceWallStick = 314, Style3ServicePlayerFacts = 315,
		Style3Service386Spawn = 316, Style3Service409Spawn = 317, Style3Service109Bomb = 318, Style3ServiceDoor = 319,
		Style3Service120Teleport = 320;

	private static FieldInfo _style3Gravity;
	private static MethodInfo _style3CountKill;

	private static float Style3Gravity()
	{
		if (_style3Gravity == null) _style3Gravity = typeof(NPC).GetField("gravity", BindingFlags.Static | BindingFlags.NonPublic);
		return (float)_style3Gravity.GetValue(null);
	}

	private static void Style3CountKillForBannersAndDropThem(NPC npc)
	{
		if (_style3CountKill == null) _style3CountKill = typeof(NPC).GetMethod("CountKillForBannersAndDropThem", BindingFlags.Instance | BindingFlags.NonPublic);
		_style3CountKill.Invoke(npc, null);
	}

	/// After a spawn the native side may read the child from the peer table in the same call: repack its row.
	private static void Style3RefreshPeer(int index)
	{
		InvalidateContext();
		if (index >= 0 && index < NpcSlots && Main.npc[index] != null) PackPeer(Main.npc[index], index, ref PeerRow(index));
	}

	static partial void PresentationStyle3(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style3PresentationGnomeDust:
				for (int i = 0; i < c.Ints[1]; i++)
				{
					npc.position += npc.netOffset;
					int num3 = Dust.NewDust(npc.position, npc.width, npc.height, 43, 0f, 0f, 254, Color.White, 0.5f);
					Main.dust[num3].velocity *= 0.2f;
					npc.position -= npc.netOffset;
				}
				break;
			case Style3Presentation586:
				if (c.Ints[1] != 0)
				{
					for (int j = 0; j < 35; j++)
					{
						Dust dust = Dust.NewDustDirect(npc.position, npc.width, npc.height, 5);
						dust.velocity *= 1f;
						dust.scale = 1f + Main.rand.NextFloat() * 0.5f;
						dust.fadeIn = 1.5f + Main.rand.NextFloat() * 0.5f;
						dust.velocity += npc.velocity * 0.5f;
					}
				}
				npc.position += npc.netOffset;
				if (npc.alpha != 0)
				{
					for (int k = 0; k < 2; k++)
					{
						Dust dust2 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 5);
						dust2.velocity *= 1f;
						dust2.scale = 1f + Main.rand.NextFloat() * 0.5f;
						dust2.fadeIn = 1.5f + Main.rand.NextFloat() * 0.5f;
						dust2.velocity += npc.velocity * 0.3f;
					}
				}
				if (Main.rand.Next(3) == 0)
				{
					Dust dust3 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 5);
					dust3.velocity *= 0f;
					dust3.alpha = 120;
					dust3.scale = 0.7f + Main.rand.NextFloat() * 0.5f;
					dust3.velocity += npc.velocity * 0.3f;
				}
				npc.position -= npc.netOffset;
				break;
			case Style3Presentation480Charge:
			{
				npc.position += npc.netOffset;
				if ((c.Ints[1] & 1) != 0) SoundEngine.PlaySound(4, (int)npc.position.X, (int)npc.position.Y, 17);
				if ((c.Ints[1] & 2) != 0)
				{
					float num26 = c.Floats[0];
					Vector2 vector6 = npc.Top + new Vector2(npc.spriteDirection * 6, 6f);
					float num27 = MathHelper.Lerp(20f, 30f, (num26 * 3f + 50f) / 182f);
					Main.rand.NextFloat();
					for (float num28 = 0f; num28 < 2f; num28++)
					{
						Vector2 vector7 = Vector2.UnitY.RotatedByRandom(6.2831854820251465) * (Main.rand.NextFloat() * 0.5f + 0.5f);
						Dust obj = Main.dust[Dust.NewDust(vector6, 0, 0, 228)];
						obj.position = vector6 + vector7 * num27;
						obj.noGravity = true;
						obj.velocity = vector7 * 2f;
						obj.scale = 0.5f + Main.rand.NextFloat() * 0.5f;
					}
				}
				Lighting.AddLight(npc.Center, 0.9f, 0.75f, 0.1f);
				npc.position -= npc.netOffset;
				break;
			}
			case Style3Presentation480GazeFx:
			{
				npc.position += npc.netOffset;
				Lighting.AddLight(npc.Center, 0.9f, 0.75f, 0.1f);
				float num29 = c.Floats[0];
				if (num29 < 180f && (Main.rand.Next(3) == 0 || npc.ai[2] % 3f == 0f))
				{
					Vector2 vector8 = npc.Top + new Vector2(npc.spriteDirection * 10, 10f);
					float num30 = MathHelper.Lerp(20f, 30f, (num29 * 3f + 50f) / 182f);
					Main.rand.NextFloat();
					for (float num31 = 0f; num31 < 1f; num31++)
					{
						Vector2 vector9 = Vector2.UnitY.RotatedByRandom(6.2831854820251465) * (Main.rand.NextFloat() * 0.5f + 0.5f);
						Dust obj2 = Main.dust[Dust.NewDust(vector8, 0, 0, 228)];
						obj2.position = vector8 + vector9 * num30;
						obj2.noGravity = true;
						obj2.velocity = vector9 * 4f;
						obj2.scale = 0.5f + Main.rand.NextFloat();
					}
				}
				npc.position -= npc.netOffset;
				break;
			}
			case Style3Presentation471Dust:
			{
				Vector2 center7 = new Vector2(c.Floats[0], c.Floats[1]);
				for (int m = 0; m < 2; m++)
				{
					Vector2 vector13 = center7;
					Vector2 vector14 = new Vector2(Main.rand.Next(-100, 101), Main.rand.Next(-100, 101));
					vector14.Normalize();
					vector14 *= (float)Main.rand.Next(0, 100) * 0.1f;
					Vector2 vector15 = vector13 + vector14;
					vector14.Normalize();
					vector14 *= (float)Main.rand.Next(50, 90) * 0.1f;
					int num38 = Dust.NewDust(vector15, 1, 1, 27);
					Main.dust[num38].velocity = -vector14 * 0.3f;
					Main.dust[num38].alpha = 100;
					if (Main.rand.Next(2) == 0)
					{
						Main.dust[num38].noGravity = true;
						Main.dust[num38].scale += 0.3f;
					}
				}
				break;
			}
			case Style3Presentation415Dust:
				npc.position += npc.netOffset;
				for (int num46 = 0; num46 < 20; num46++)
				{
					Vector2 vector17 = npc.Center + Vector2.UnitX * npc.spriteDirection * 40f;
					Dust obj3 = Main.dust[Dust.NewDust(vector17, 0, 0, 259)];
					Vector2 vector18 = Vector2.UnitY.RotatedByRandom(6.2831854820251465);
					obj3.position = vector17 + vector18 * 4f;
					obj3.velocity = vector18 * 2f + Vector2.UnitX * Main.rand.NextFloat() * npc.spriteDirection * 3f;
					obj3.scale = 0.3f + vector18.X * (float)(-npc.spriteDirection);
					obj3.fadeIn = 0.7f;
					obj3.noGravity = true;
				}
				npc.position -= npc.netOffset;
				break;
			case Style3Presentation428Dust:
			{
				npc.position += npc.netOffset;
				Dust dust4 = Main.dust[Dust.NewDust(npc.position, npc.width, npc.height, 229)];
				dust4.noGravity = true;
				dust4.scale = 1f;
				dust4.noLight = true;
				dust4.velocity = npc.DirectionFrom(dust4.position) * dust4.velocity.Length();
				dust4.position -= dust4.velocity * 5f;
				dust4.position.X += npc.direction * 6;
				dust4.position.Y += 4f;
				npc.position -= npc.netOffset;
				break;
			}
			case Style3Presentation427Dust:
			{
				npc.position += npc.netOffset;
				Dust obj4 = Main.dust[Dust.NewDust(npc.position, npc.width, npc.height, 229)];
				obj4.noGravity = true;
				obj4.scale = 1f;
				obj4.noLight = true;
				npc.position -= npc.netOffset;
				break;
			}
			case Style3Presentation590:
			{
				npc.position += npc.netOffset;
				int num53 = (int)(npc.position.Y + 6f) / 16;
				if (npc.spriteDirection < 0)
				{
					int num54 = (int)(npc.Center.X - 22f) / 16;
					Tile tileSafely = Framing.GetTileSafely(num54, num53);
					Tile tileSafely2 = Framing.GetTileSafely(num54 + 1, num53);
					if (WorldGen.InWorld(num54, num53) && tileSafely2.liquid == 0 && tileSafely.liquid == 0)
					{
						Lighting.AddLight(num54, num53, 1f, 0.95f, 0.8f);
						if (Main.rand.Next(30) == 0) Dust.NewDust(new Vector2(npc.Center.X - 22f, npc.position.Y + 6f), 1, 1, 6);
					}
				}
				else
				{
					int num55 = (int)(npc.Center.X + 14f) / 16;
					Tile tileSafely3 = Framing.GetTileSafely(num55, num53);
					Tile tileSafely4 = Framing.GetTileSafely(num55 - 1, num53);
					if (WorldGen.InWorld(num55, num53) && tileSafely4.liquid == 0 && tileSafely3.liquid == 0)
					{
						Lighting.AddLight(num55, num53, 1f, 0.95f, 0.8f);
						if (Main.rand.Next(30) == 0) Dust.NewDust(new Vector2(npc.Center.X + 14f, npc.position.Y + 6f), 1, 1, 6);
					}
				}
				npc.position -= npc.netOffset;
				break;
			}
			case Style3Presentation591:
				npc.position += npc.netOffset;
				if (!npc.wet)
				{
					if (npc.spriteDirection < 0)
					{
						Lighting.AddLight(new Vector2(npc.Center.X - 36f, npc.position.Y + 24f), 1f, 0.95f, 0.8f);
						if (npc.ai[2] == 0f && Main.rand.Next(30) == 0) Dust.NewDust(new Vector2(npc.Center.X - 36f, npc.position.Y + 24f), 1, 1, 6);
					}
					else
					{
						Lighting.AddLight(new Vector2(npc.Center.X + 28f, npc.position.Y + 24f), 1f, 0.95f, 0.8f);
						if (npc.ai[2] == 0f && Main.rand.Next(30) == 0) Dust.NewDust(new Vector2(npc.Center.X + 28f, npc.position.Y + 24f), 1, 1, 6);
					}
				}
				npc.position -= npc.netOffset;
				break;
			case Style3Presentation120Teleport:
			{
				npc.position += npc.netOffset;
				SoundEngine.PlaySound(SoundID.Item8, npc.position);
				Vector2 vector19 = new Vector2(npc.position.X + (float)npc.width * 0.5f, npc.position.Y + (float)npc.height * 0.5f);
				float num59 = npc.oldPos[2].X + (float)npc.width * 0.5f - vector19.X;
				float num60 = npc.oldPos[2].Y + (float)npc.height * 0.5f - vector19.Y;
				float num61 = (float)Math.Sqrt(num59 * num59 + num60 * num60);
				num61 = 2f / num61;
				num59 *= num61;
				num60 *= num61;
				for (int num62 = 0; num62 < 20; num62++)
				{
					int num63 = Dust.NewDust(npc.position, npc.width, npc.height, 71, num59, num60, 200, default(Color), 2f);
					Main.dust[num63].noGravity = true;
					Main.dust[num63].velocity.X *= 2f;
				}
				for (int num64 = 0; num64 < 20; num64++)
				{
					int num65 = Dust.NewDust(npc.oldPos[2], npc.width, npc.height, 71, 0f - num59, 0f - num60, 200, default(Color), 2f);
					Main.dust[num65].noGravity = true;
					Main.dust[num65].velocity.X *= 2f;
				}
				npc.position -= npc.netOffset;
				break;
			}
			case Style3PresentationLight:
			{
				int type = c.Ints[1];
				if (type >= 277 && type <= 280) Lighting.AddLight((int)npc.Center.X / 16, (int)npc.Center.Y / 16, 0.2f, 0.1f, 0f);
				else if (type == 520) Lighting.AddLight(npc.Top + new Vector2(0f, 20f), 0.3f, 0.3f, 0.7f);
				else if (type == 525) Lighting.AddLight(npc.Top + new Vector2(0f, 15f), new Vector3(0.7f, 1f, 0.2f) * 0.5f);
				else if (type == 526) Lighting.AddLight(npc.Top + new Vector2(0f, 15f), new Vector3(1f, 1f, 0.5f) * 0.4f);
				else if (type == 527) Lighting.AddLight(npc.Top + new Vector2(0f, 15f), new Vector3(0.6f, 0.3f, 1f) * 0.4f);
				else return;
				break;
			}
			case Style3Presentation425Dust:
				if (Main.rand.Next(3) == 0)
				{
					npc.position += npc.netOffset;
					Vector2 vector25 = npc.Center + new Vector2(npc.direction * -14, -8f) - Vector2.One * 4f;
					Vector2 vector26 = new Vector2(npc.direction * -6, 12f) * 0.2f + Utils.RandomVector2(Main.rand, -1f, 1f) * 0.1f;
					Dust obj5 = Main.dust[Dust.NewDust(vector25, 8, 8, 229, vector26.X, vector26.Y, 100, Color.Transparent, 1f + Main.rand.NextFloat() * 0.5f)];
					obj5.noGravity = true;
					obj5.velocity = vector26;
					obj5.customData = npc;
					npc.position -= npc.netOffset;
				}
				break;
			case Style3Presentation426Dust:
				if (Main.rand.Next(6) == 0 && npc.ai[1] <= 20f)
				{
					npc.position += npc.netOffset;
					Dust obj6 = Main.dust[Dust.NewDust(npc.Center + new Vector2((npc.spriteDirection == 1) ? 8 : (-20), -20f), 8, 8, 229, npc.velocity.X, npc.velocity.Y, 100)];
					obj6.velocity = obj6.velocity / 4f + npc.velocity / 2f;
					obj6.scale = 0.6f;
					obj6.noLight = true;
					npc.position -= npc.netOffset;
				}
				if (npc.ai[1] >= 57f)
				{
					npc.position += npc.netOffset;
					int num133 = Utils.SelectRandom<int>(Main.rand, 161, 229);
					Dust obj7 = Main.dust[Dust.NewDust(npc.Center + new Vector2((npc.spriteDirection == 1) ? 8 : (-20), -20f), 8, 8, num133, npc.velocity.X, npc.velocity.Y, 100)];
					obj7.velocity = obj7.velocity / 4f + npc.DirectionTo(Main.player[npc.target].Top);
					obj7.scale = 1.2f;
					obj7.noLight = true;
					npc.position -= npc.netOffset;
				}
				if (Main.rand.Next(6) == 0)
				{
					npc.position += npc.netOffset;
					Dust dust5 = Main.dust[Dust.NewDust(npc.Center, 2, 2, 229)];
					dust5.position = npc.Center + new Vector2((npc.spriteDirection == 1) ? 26 : (-26), 24f);
					dust5.velocity.X = 0f;
					if (dust5.velocity.Y < 0f) dust5.velocity.Y = 0f;
					dust5.noGravity = true;
					dust5.scale = 1f;
					dust5.noLight = true;
					npc.position -= npc.netOffset;
				}
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle3(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style3ServiceWind:
				result.BoolValue = B(WorldGen.InAPlaceWithWind(npc.position, npc.width, npc.height));
				break;
			case Style3ServiceGnomePlace:
			{
				int num = c.Ints[1];
				int num2 = c.Ints[2];
				if (TileObject.CanPlace(num, num2 - 1, 567, 0, npc.direction, out var _, onlyCheck: true) && WorldGen.PlaceTile(num, num2 - 1, 567, mute: false, forced: false, -1, Main.rand.Next(5)))
				{
					if (Main.netMode == 2) NetMessage.SendTileSquare(-1, num, num2 - 2, 1, 2);
					if (Main.netMode != 1)
					{
						if (npc.IsNPCValidForBestiaryKillCredit()) Main.BestiaryTracker.Kills.RegisterKill(npc);
						Style3CountKillForBannersAndDropThem(npc);
					}
					npc.life = 0;
					npc.active = false;
					AchievementsHelper.NotifyProgressionEvent(24);
					result.BoolValue = 1;
					InvalidateContext();
				}
				break;
			}
			case Style3ServicePeerLocalAi:
			{
				int num11 = c.Ints[1];
				if (Main.npc[num11].localAI[0] == 0f) Main.npc[num11].localAI[0] = 1f;
				break;
			}
			case Style3Service383Spawn:
			{
				int num13 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X, (int)npc.Center.Y, 384, npc.whoAmI);
				npc.ai[2] = num13 + 1;
				npc.localAI[0] = -1f;
				npc.netUpdate = true;
				Main.npc[num13].ai[0] = npc.whoAmI;
				Main.npc[num13].netUpdate = true;
				Style3RefreshPeer(num13);
				break;
			}
			case Style3ServiceKnockback:
				npc.knockBackResist = npc.GetKnockbackMultiplier_ScaledByDifficulty(c.Floats[0]);
				result.FloatValue = npc.knockBackResist;
				break;
			case Style3Service480Gaze:
			{
				int num24 = 60;
				if (npc.life < npc.lifeMax / 3) num24 = 90;
				Player player2 = Main.player[Main.myPlayer];
				if (player2.dead || !player2.active || player2.FindBuffIndex(156) != -1) break;
				Vector2 vector10 = player2.Center - npc.Center;
				if (!(vector10.Length() < 700f)) break;
				bool flag3 = vector10.Length() < 30f;
				if (!flag3)
				{
					float x = (MathF.PI / 4f).ToRotationVector2().X;
					Vector2 vector11 = Vector2.Normalize(vector10);
					if (vector11.X > x || vector11.X < 0f - x) flag3 = true;
				}
				if (((player2.Center.X < npc.Center.X && npc.direction < 0 && player2.direction > 0) || (player2.Center.X > npc.Center.X && npc.direction > 0 && player2.direction < 0)) && flag3 && (Collision.CanHitLine(npc.Center, 1, 1, player2.Center, 1, 1) || Collision.CanHitLine(npc.Center - Vector2.UnitY * 16f, 1, 1, player2.Center, 1, 1) || Collision.CanHitLine(npc.Center + Vector2.UnitY * 8f, 1, 1, player2.Center, 1, 1)) && !player2.creativeGodMode)
				{
					player2.AddBuff(156, num24 + (int)npc.ai[2] * -1);
					InvalidateContext();
				}
				break;
			}
			case Style3ServiceTransform:
				npc.Transform(c.Ints[1], 0f, 0f, 0f, 0f, c.Ints[2] != 0);
				InvalidateContext();
				break;
			case Style3ServiceNotDiscouraged:
				result.BoolValue = B(NPC.DespawnEncouragement_AIStyle3_Fighters_NotDiscouraged(npc.type, npc.position, npc));
				break;
			case Style3Service463Burst:
			{
				npc.localAI[3] = 30f;
				int num67 = Main.rand.Next(3, 6);
				int[] array = new int[num67];
				int num68 = 0;
				for (int num69 = 0; num69 < 255; num69++)
				{
					if (Main.player[num69].active && !Main.player[num69].dead && Collision.CanHitLine(npc.position, npc.width, npc.height, Main.player[num69].position, Main.player[num69].width, Main.player[num69].height))
					{
						array[num68] = num69;
						num68++;
						if (num68 == num67) break;
					}
				}
				if (num68 > 1)
				{
					for (int num70 = 0; num70 < 100; num70++)
					{
						int num71 = Main.rand.Next(num68);
						int num72;
						for (num72 = num71; num72 == num71; num72 = Main.rand.Next(num68))
						{
						}
						int num73 = array[num71];
						array[num71] = array[num72];
						array[num72] = num73;
					}
				}
				Vector2 vector20 = new Vector2(-1f, -1f);
				for (int num74 = 0; num74 < num68; num74++)
				{
					Vector2 vector21 = Main.npc[array[num74]].Center - npc.Center;
					vector21.Normalize();
					vector20 += vector21;
				}
				vector20.Normalize();
				for (int num75 = 0; num75 < num67; num75++)
				{
					float num76 = Main.rand.Next(8, 13);
					Vector2 vector22 = new Vector2(Main.rand.Next(-100, 101), Main.rand.Next(-100, 101));
					vector22.Normalize();
					if (num68 > 0)
					{
						vector22 += vector20;
						vector22.Normalize();
					}
					vector22 *= num76;
					if (num68 > 0)
					{
						num68--;
						vector22 = Main.player[array[num68]].Center - npc.Center;
						vector22.Normalize();
						vector22 *= num76;
					}
					int attackDamage_ForProjectiles = npc.GetAttackDamage_ForProjectiles(15f, 25f);
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X, npc.position.Y + (float)(npc.width / 4), vector22.X, vector22.Y, 498, attackDamage_ForProjectiles, 1f, Main.myPlayer);
				}
				break;
			}
			case Style3Service460Knockback:
			{
				float gravity = Style3Gravity();
				if (npc.velocity.Y < 0f - gravity || npc.velocity.Y > gravity) npc.knockBackResist = 0f;
				else npc.knockBackResist = npc.GetKnockbackMultiplier_ScaledByDifficulty(0.25f);
				break;
			}
			case Style3ServiceGravity:
				result.FloatValue = Style3Gravity();
				break;
			case Style3ServiceSeparate:
			{
				float s = c.Floats[0];
				for (int i = 0; i < Main.maxNPCs; i++)
				{
					if (i != npc.whoAmI && Main.npc[i].active && Main.npc[i].type == npc.type && Math.Abs(npc.position.X - Main.npc[i].position.X) + Math.Abs(npc.position.Y - Main.npc[i].position.Y) < (float)npc.width)
					{
						Vector2 v = npc.velocity;
						if (npc.position.X < Main.npc[i].position.X) v.X -= s;
						else v.X += s;
						if (npc.position.Y < Main.npc[i].position.Y) v.Y -= s;
						else v.Y += s;
						npc.velocity = v;
					}
				}
				break;
			}
			case Style3Service425Burst:
			{
				int num122 = 20;
				Vector2 chaserPosition = npc.Center + new Vector2(npc.direction * 30, 2f);
				Vector2 vector28 = npc.DirectionTo(Main.player[npc.target].Center) * num122;
				if (vector28.HasNaNs()) vector28 = new Vector2(npc.direction * num122, 0f);
				int num123 = 2;
				Utils.ChaseResults chaseResults = Utils.GetChaseResults(chaserPosition, num122, Main.player[npc.target].Center, Main.player[npc.target].velocity * 0.5f / num123);
				if (chaseResults.InterceptionHappens)
				{
					Vector2 vector29 = chaseResults.ChaserVelocity / num123;
					vector28.X = vector29.X;
					vector28.Y = vector29.Y;
				}
				int attackDamage_ForProjectiles2 = npc.GetAttackDamage_ForProjectiles(75f, 50f);
				for (int num124 = 0; num124 < 4; num124++)
				{
					Vector2 vector30 = vector28 + Utils.RandomVector2(Main.rand, -0.8f, 0.8f) * ((num124 != 0) ? 1 : 0);
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), chaserPosition.X, chaserPosition.Y, vector30.X, vector30.Y, 577, attackDamage_ForProjectiles2, 1f, Main.myPlayer);
				}
				break;
			}
			case Style3ServiceAttackDamage:
				result.IntValue = npc.GetAttackDamage_ForProjectiles(c.Floats[0], c.Floats[1]);
				break;
			case Style3ServiceWallStick:
			{
				int num136 = c.Ints[1];
				if (npc.NPCCanStickToWalls(num136) && npc.TryMoveToTransformableSpaceInto(num136))
				{
					npc.Transform(num136, 0f, 0f, 0f, 0f, withReposition: false);
					npc.localAI[1] = 12f;
					InvalidateContext();
				}
				break;
			}
			case Style3ServicePlayerFacts:
			{
				Player p = Main.player[c.Ints[1]];
				int bits = 0;
				if (p.frozen) bits |= 1;
				if (p.ZoneGraveyard) bits |= 2;
				if (p.insideUnbreakableWalls) bits |= 4;
				if (p.stealth == 0f) bits |= 8;
				result.IntValue = bits;
				break;
			}
			case Style3Service386Spawn:
			{
				int num149 = (int)npc.position.X / 16;
				int num150 = (int)npc.position.Y / 16;
				int num151 = (int)npc.position.X / 16;
				int num152 = (int)npc.position.Y / 16;
				int num153 = 5;
				int num154 = 0;
				bool flag15 = false;
				int num155 = 2;
				int num156 = 0;
				while (!flag15 && num154 < 100)
				{
					num154++;
					int num157 = Main.rand.Next(num149 - num153, num149 + num153);
					for (int num158 = Main.rand.Next(num150 - num153, num150 + num153); num158 < num150 + num153; num158++)
					{
						if ((num158 < num150 - num155 || num158 > num150 + num155 || num157 < num149 - num155 || num157 > num149 + num155) && (num158 < num152 - num156 || num158 > num152 + num156 || num157 < num151 - num156 || num157 > num151 + num156) && Main.tile[num157, num158].nactive())
						{
							bool flag16 = true;
							if (Main.tile[num157, num158 - 1].lava()) flag16 = false;
							if (flag16 && Main.tileSolid[Main.tile[num157, num158].type] && !Collision.SolidTiles(num157 - 1, num157 + 1, num158 - 4, num158 - 1))
							{
								int num159 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), num157 * 16 - npc.width / 2, num158 * 16, 387);
								Main.npc[num159].position = new Vector2(Main.npc[num159].position.X, num158 * 16 - Main.npc[num159].height);
								flag15 = true;
								npc.netUpdate = true;
								Style3RefreshPeer(num159);
								break;
							}
						}
					}
				}
				break;
			}
			case Style3Service409Spawn:
			{
				int num174 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X, (int)npc.Center.Y, 410, npc.whoAmI);
				Main.npc[num174].velocity = new Vector2(c.Floats[0], -6f + c.Floats[1]);
				Style3RefreshPeer(num174);
				break;
			}
			case Style3Service109Bomb:
			{
				int num186 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], 75, 80, 0f, Main.myPlayer);
				Main.projectile[num186].timeLeft = 300;
				break;
			}
			case Style3ServiceDoor:
			{
				int num200 = c.Ints[1];
				int y = c.Ints[2];
				bool flag29 = c.Ints[3] != 0;
				int num58 = c.Ints[4];
				WorldGen.KillTile(num200, y, fail: true);
				if ((Main.netMode != 1 || !flag29) && flag29 && Main.netMode != 1)
				{
					if (npc.type == 26)
					{
						WorldGen.KillTile(num200, y);
						if (Main.netMode == 2) NetMessage.SendData(17, -1, -1, null, 0, num200, y);
					}
					else
					{
						if (Main.tile[num200, y].type == 10)
						{
							bool flag30 = WorldGen.OpenDoor(num200, y, npc.direction);
							if (!flag30)
							{
								npc.ai[3] = num58;
								npc.netUpdate = true;
							}
							if ((Main.netMode == 2) & flag30) NetMessage.SendData(19, -1, -1, null, 0, num200, y, npc.direction);
						}
						if (Main.tile[num200, y].type == 388)
						{
							bool flag31 = WorldGen.ShiftTallGate(num200, y, closing: false);
							if (!flag31)
							{
								npc.ai[3] = num58;
								npc.netUpdate = true;
							}
							if ((Main.netMode == 2) & flag31) NetMessage.SendData(19, -1, -1, null, 4, num200, y);
						}
					}
				}
				break;
			}
			case Style3Service120Teleport:
			{
				int targetTileX = (int)Main.player[npc.target].Center.X / 16;
				int targetTileY = (int)Main.player[npc.target].Center.Y / 16;
				Vector2 chosenTile = Vector2.Zero;
				if (npc.AI_AttemptToFindTeleportSpot(ref chosenTile, targetTileX, targetTileY, 20, 9))
				{
					npc.position = new Vector2(chosenTile.X * 16f - (float)(npc.width / 2), npc.position.Y);
					npc.position = new Vector2(npc.position.X, chosenTile.Y * 16f - (float)npc.height);
					npc.ai[3] = -120f;
					npc.netUpdate = true;
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
