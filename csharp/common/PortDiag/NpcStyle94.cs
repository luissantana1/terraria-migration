using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;
using Terraria.WorldBuilding;

namespace Terraria.PortDiag;

// NPC AI style 94 (lunar pillars), the host side of rust/crates/terraria_rs/src/npc/ai_094.rs (presentation ids 9400,
// 9404; service ids 9401..=9407). The bodies are the pristine statements of the aiStyle == 94 block of NPC.AI() (NPC.cs
// 39388), with `this` as `npc`; the Main.rand draws inside them happen here, in the pristine order.
internal static unsafe partial class NpcBridge
{
	private const int Style94PresentationDying = 9400, Style94PresentationIdleDust = 9404;
	private const int Style94ServiceDeath = 9401, Style94ServiceShield = 9402, Style94ServiceHover = 9403, Style94ServiceStardust = 9405, Style94ServiceVortex = 9406, Style94ServiceSolar = 9407;

	private static Action<NPC> _style94StardustMark;

	private static void Style94SpawnStardustMark(NPC npc)
	{
		if (_style94StardustMark == null)
		{
			MethodInfo method = typeof(NPC).GetMethod("SpawnStardustMark_StardustTower", BindingFlags.Instance | BindingFlags.NonPublic);
			_style94StardustMark = (Action<NPC>)Delegate.CreateDelegate(typeof(Action<NPC>), method);
		}
		_style94StardustMark(npc);
	}

	static partial void PresentationStyle94(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style94PresentationDying:
				Style94DyingDust(npc);
				break;
			case Style94PresentationIdleDust:
			{
				int dustType = c.Ints[1];
				bool black = c.Ints[2] != 0;
				if (Main.rand.Next(5) == 0)
				{
					Dust dust13 = Main.dust[Dust.NewDust(npc.Left, npc.width, npc.height / 2, 241)];
					dust13.position = npc.Center + Vector2.UnitY.RotatedByRandom(2.094395160675049) * new Vector2(npc.width / 2, npc.height / 2) * (0.8f + Main.rand.NextFloat() * 0.2f);
					dust13.velocity.X = 0f;
					dust13.velocity.Y = Math.Abs(dust13.velocity.Y) * 0.25f;
				}
				for (int num1383 = 0; num1383 < 3; num1383++)
				{
					if (Main.rand.Next(5) == 0)
					{
						Dust dust14 = Main.dust[Dust.NewDust(npc.Top + new Vector2((float)(-npc.width) * (0.33f - 0.11f * (float)num1383), -20f), (int)((float)npc.width * (0.66f - 0.22f * (float)num1383)), 20, dustType)];
						dust14.velocity.X = 0f;
						dust14.velocity.Y = (0f - Math.Abs(dust14.velocity.Y - (float)num1383 + npc.velocity.Y - 4f)) * 1f;
						dust14.noGravity = true;
						dust14.fadeIn = 1f;
						if (black) dust14.color = Color.Black;
						dust14.scale = 1f + Main.rand.NextFloat() + (float)num1383 * 0.3f;
					}
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	private static void Style94DyingDust(NPC npc)
	{
		int num1368 = 6;
		switch (npc.type)
		{
		case 517:
			num1368 = 127;
			break;
		case 422:
			num1368 = 229;
			break;
		case 507:
			num1368 = 242;
			break;
		case 493:
			num1368 = 135;
			break;
		}
		if (Main.rand.Next(5) == 0 && npc.ai[1] < 120f)
		{
			for (int num1369 = 0; num1369 < 3; num1369++)
			{
				Dust dust9 = Main.dust[Dust.NewDust(npc.Left, npc.width, npc.height / 2, num1368)];
				dust9.position = npc.Center + Vector2.UnitY.RotatedByRandom(4.188790321350098) * new Vector2((float)npc.width * 1.5f, (float)npc.height * 1.1f) * 0.8f * (0.8f + Main.rand.NextFloat() * 0.2f);
				dust9.velocity.X = 0f;
				dust9.velocity.Y = (0f - Math.Abs(dust9.velocity.Y - (float)num1369 + npc.velocity.Y - 4f)) * 3f;
				dust9.noGravity = true;
				dust9.fadeIn = 1f;
				dust9.scale = 1f + Main.rand.NextFloat() + (float)num1369 * 0.3f;
			}
		}
		if (npc.ai[1] < 150f)
		{
			for (int num1370 = 0; num1370 < 3; num1370++)
			{
				if (Main.rand.Next(4) == 0)
				{
					Dust dust10 = Main.dust[Dust.NewDust(npc.Top + new Vector2((float)(-npc.width) * (0.33f - 0.11f * (float)num1370), -20f), (int)((float)npc.width * (0.66f - 0.22f * (float)num1370)), 20, num1368)];
					dust10.velocity.X = 0f;
					dust10.velocity.Y = (0f - Math.Abs(dust10.velocity.Y - (float)num1370 + npc.velocity.Y - 4f)) * (1f + npc.ai[1] / 180f * 0.5f);
					dust10.noGravity = true;
					dust10.fadeIn = 1f;
					dust10.scale = 1f + Main.rand.NextFloat() + (float)num1370 * 0.3f;
				}
			}
		}
		if (Main.rand.Next(5) == 0 && npc.ai[1] < 150f)
		{
			for (int num1371 = 0; num1371 < 3; num1371++)
			{
				Vector2 vector193 = npc.Center + Vector2.UnitY.RotatedByRandom(4.188790321350098) * new Vector2(npc.width, npc.height) * 0.7f * Main.rand.NextFloat();
				float num1372 = 1f + Main.rand.NextFloat() * 2f + npc.ai[1] / 180f * 4f;
				for (int num1373 = 0; num1373 < 6; num1373++)
				{
					Dust dust11 = Main.dust[Dust.NewDust(vector193, 4, 4, num1368)];
					dust11.position = vector193;
					dust11.velocity.X *= num1372;
					dust11.velocity.Y = (0f - Math.Abs(dust11.velocity.Y)) * num1372;
					dust11.noGravity = true;
					dust11.fadeIn = 1f;
					dust11.scale = 1.5f + Main.rand.NextFloat() + (float)num1373 * 0.13f;
				}
				SoundEngine.PlaySound(3, vector193, Utils.SelectRandom<int>(Main.rand, 1, 18));
			}
		}
		if (Main.rand.Next(3) != 0 && npc.ai[1] < 150f)
		{
			Dust dust12 = Main.dust[Dust.NewDust(npc.Left, npc.width, npc.height / 2, 241)];
			dust12.position = npc.Center + Vector2.UnitY.RotatedByRandom(4.188790321350098) * new Vector2(npc.width / 2, npc.height / 2) * (0.8f + Main.rand.NextFloat() * 0.2f);
			dust12.velocity.X = 0f;
			dust12.velocity.Y = Math.Abs(dust12.velocity.Y) * 0.25f;
		}
		if (npc.ai[1] % 60f == 1f)
		{
			SoundEngine.PlaySound(4, npc.Center, 22);
		}
	}

	static partial void ServiceStyle94(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style94ServiceDeath:
				npc.life = 0;
				npc.HitEffect(0, 1337.0);
				npc.checkDead();
				InvalidateContext();
				break;
			case Style94ServiceShield:
			{
				if (npc.ai[3] > 0f)
				{
					bool flag102 = npc.dontTakeDamage;
					switch (npc.type)
					{
					case 517:
						flag102 = NPC.ShieldStrengthTowerSolar != 0;
						break;
					case 422:
						flag102 = NPC.ShieldStrengthTowerVortex != 0;
						break;
					case 507:
						flag102 = NPC.ShieldStrengthTowerNebula != 0;
						break;
					case 493:
						flag102 = NPC.ShieldStrengthTowerStardust != 0;
						break;
					}
					if (flag102 != npc.dontTakeDamage)
					{
						SoundEngine.PlaySound(SoundID.NPCDeath58, npc.position);
					}
					else if (npc.ai[3] == 1f)
					{
						SoundEngine.PlaySound(SoundID.NPCDeath3, npc.position);
					}
					npc.ai[3]++;
					if (npc.ai[3] > 120f)
					{
						npc.ai[3] = 0f;
					}
				}
				switch (npc.type)
				{
				case 517:
					npc.dontTakeDamage = NPC.ShieldStrengthTowerSolar != 0;
					break;
				case 422:
					npc.dontTakeDamage = NPC.ShieldStrengthTowerVortex != 0;
					break;
				case 507:
					npc.dontTakeDamage = NPC.ShieldStrengthTowerNebula != 0;
					break;
				case 493:
					npc.dontTakeDamage = NPC.ShieldStrengthTowerStardust != 0;
					break;
				}
				break;
			}
			case Style94ServiceHover:
			{
				Point origin = npc.Bottom.ToTileCoordinates();
				int maxDistance = 10;
				int num1374 = 20;
				int num1375 = 30;
				int num1376 = 60;
				if (WorldGen.InWorld(origin.X, origin.Y, num1376) && Main.tile[origin.X, origin.Y] != null)
				{
					if (WorldUtils.Find(origin, Searches.Chain(new Searches.Down(maxDistance), new Terraria.WorldBuilding.Conditions.IsSolid()), out var result2))
					{
						float num1377 = 1f - (float)Math.Abs(origin.Y - result2.Y) / 10f;
						Vector2 pos = npc.position; pos.Y -= 1.5f * num1377; npc.position = pos;
					}
					else if (!WorldUtils.Find(origin, Searches.Chain(new Searches.Down(num1374), new Terraria.WorldBuilding.Conditions.IsSolid()), out result2))
					{
						float num1378 = 1f;
						if (WorldUtils.Find(origin, Searches.Chain(new Searches.Down(num1375), new Terraria.WorldBuilding.Conditions.IsSolid()), out result2))
						{
							num1378 = Utils.GetLerpValue(num1374, num1375, Math.Abs(origin.Y - result2.Y), clamped: true);
						}
						Vector2 pos = npc.position; pos.Y += 1.5f * num1378; npc.position = pos;
					}
				}
				result.BoolValue = B(Main.isThereAWorldSurface);
				break;
			}
			case Style94ServiceStardust:
				Style94SpawnStardustMark(npc);
				InvalidateContext();
				break;
			case Style94ServiceVortex:
				Style94VortexAttacks(npc);
				InvalidateContext();
				break;
			case Style94ServiceSolar:
			{
				Vector2 vector195 = npc.Top + new Vector2((float)(-npc.width) * 0.33f, -20f) + new Vector2((float)npc.width * 0.66f, 20f) * Utils.RandomVector2(Main.rand, 0f, 1f);
				Vector2 vector196 = -Vector2.UnitY.RotatedByRandom(0.7853981852531433) * (7f + Main.rand.NextFloat() * 5f);
				int num1395 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)vector195.X, (int)vector195.Y, 519, npc.whoAmI);
				Main.npc[num1395].velocity = vector196;
				Main.npc[num1395].netUpdate = true;
				npc.ai[1] = 60f;
				InvalidateContext();
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	// The two vortex attack blocks (type 422), verbatim.
	private static void Style94VortexAttacks(NPC npc)
	{
		if (Main.netMode != 1 && npc.ai[1] <= 0f && Main.player[npc.target].active && !Main.player[npc.target].dead && npc.Distance(Main.player[npc.target].Center) < 3240f && !Collision.CanHitLine(npc.Center, 0, 0, Main.player[npc.target].Center, 0, 0))
		{
			npc.ai[1] = 60 + Main.rand.Next(120);
			Point point6 = Main.player[npc.target].Top.ToTileCoordinates();
			bool flag103 = NPC.CountNPCS(428) + NPC.CountNPCS(427) + NPC.CountNPCS(426) < 14;
			for (int num1386 = 0; num1386 < 10; num1386++)
			{
				if (WorldGen.SolidTile(point6.X, point6.Y))
				{
					break;
				}
				if (point6.Y <= 10)
				{
					break;
				}
				point6.Y--;
			}
			if (flag103)
			{
				Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), point6.X * 16 + 8, point6.Y * 16 + 24, 0f, 0f, 579, 0, 0f, Main.myPlayer);
			}
			else
			{
				Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), point6.X * 16 + 8, point6.Y * 16 + 17, 0f, 0f, 578, 0, 1f, Main.myPlayer);
			}
		}
		if (Main.netMode != 1 && npc.ai[1] <= 0f && Main.player[npc.target].active && !Main.player[npc.target].dead && npc.Distance(Main.player[npc.target].Center) < 1080f && Main.player[npc.target].position.Y - npc.position.Y < 400f && NPC.CountNPCS(427) + NPC.CountNPCS(426) * 3 + NPC.CountNPCS(428) < 20)
		{
			npc.ai[1] = 420 + Main.rand.Next(360);
			Point point7 = npc.Center.ToTileCoordinates();
			Point point8 = Main.player[npc.target].Center.ToTileCoordinates();
			Vector2 vector194 = Main.player[npc.target].Center - npc.Center;
			int num1387 = 20;
			int num1388 = 3;
			int num1389 = 8;
			int num1390 = 2;
			int num1391 = 0;
			bool flag104 = false;
			if (vector194.Length() > 2000f)
			{
				flag104 = true;
			}
			while (!flag104 && num1391 < 100)
			{
				num1391++;
				int num1392 = Main.rand.Next(point8.X - num1387, point8.X + num1387 + 1);
				int num1393 = Main.rand.Next(point8.Y - num1387, point8.Y + num1387 + 1);
				if ((num1393 < point8.Y - num1389 || num1393 > point8.Y + num1389 || num1392 < point8.X - num1389 || num1392 > point8.X + num1389) && (num1393 < point7.Y - num1388 || num1393 > point7.Y + num1388 || num1392 < point7.X - num1388 || num1392 > point7.X + num1388) && !Main.tile[num1392, num1393].nactive())
				{
					bool flag105 = true;
					if (flag105 && Main.tile[num1392, num1393].lava())
					{
						flag105 = false;
					}
					if (flag105 && Collision.SolidTiles(num1392 - num1390, num1392 + num1390, num1393 - num1390, num1393 + num1390))
					{
						flag105 = false;
					}
					if (flag105 && !Collision.CanHitLine(npc.Center, 0, 0, Main.player[npc.target].Center, 0, 0))
					{
						flag105 = false;
					}
					if (flag105)
					{
						Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), num1392 * 16 + 8, num1393 * 16 + 8, 0f, 0f, 579, 0, 0f, Main.myPlayer);
						flag104 = true;
						break;
					}
				}
			}
		}
	}
}
