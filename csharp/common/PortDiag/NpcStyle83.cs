using System;
using Microsoft.Xna.Framework;
using Terraria.GameContent.Events;

namespace Terraria.PortDiag;

// NPC AI style 83 (Lunatic Cultist ritual): the host half of rust/crates/terraria_rs/src/npc/ai_083.rs. Presentation ids
// 8300..8301, service ids 8300..8306 (the style 83 block of npc.rs). Bodies are the pristine aiStyle 83 code.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle83(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 8300 || id > 8399) return;
		switch (id)
		{
			case 8300: npc.HitEffect(); break;
			case 8301: Lighting.AddLight(npc.Center, 0.8f, 0.75f, 0.55f); break;
			default: return;
		}
		handled = true;
	}

	static partial void ServiceStyle83(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 8300 || id > 8399) return;
		switch (id)
		{
			case 8300: result.BoolValue = B(Style83Setup(npc)); InvalidateContext(); break;
			case 8301:
				for (int num1241 = 0; num1241 < 2; num1241++)
				{
					Main.npc[(int)npc.localAI[num1241 + 1] - 1].ai[1] = 1f;
					Main.npc[(int)npc.localAI[num1241 + 1] - 1].netUpdate = true;
					Main.npc[(int)npc.ai[num1241] - 1].ai[3] = 0f;
					Main.npc[(int)npc.ai[num1241] - 1].TargetClosest();
					Main.npc[(int)npc.ai[num1241] - 1].netUpdate = true;
				}
				InvalidateContext();
				break;
			case 8302: Style83Tablets(npc); break;
			case 8303:
				npc.HitEffect(0, 9999.0);
				npc.active = false;
				if (Main.netMode != 1)
				{
					for (int num1249 = 0; num1249 < 6; num1249++)
					{
						float num1250 = 3f + Main.rand.NextFloat() * 6f;
						Vector2 vector151 = Vector2.UnitY.RotatedByRandom(6.2831854820251465);
						Vector2 center29 = npc.Center;
						center29 += vector151 * 30f;
						Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), center29.X, center29.Y, vector151.X * num1250, vector151.Y * num1250, 526, 0, 0f, Main.myPlayer, Main.npc[(int)npc.ai[2]].Center.X, Main.npc[(int)npc.ai[2]].Center.Y);
					}
					for (int num1251 = 0; num1251 < 20; num1251++)
					{
						if (Main.rand.Next(2) != 0)
						{
							float num1252 = 3f + Main.rand.NextFloat() * 6f;
							Vector2 vector152 = Vector2.UnitY.RotatedByRandom(6.2831854820251465);
							Vector2 center30 = npc.Center;
							center30 += vector152 * 30f;
							Vector2 vector153 = npc.Center + vector152 * (Main.rand.NextFloat() * 45f + 45f) + Vector2.UnitY * 20f;
							Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), center30.X, center30.Y, vector152.X * num1252, -20f, 526, 0, 0f, Main.myPlayer, vector153.X, vector153.Y);
						}
					}
				}
				break;
			case 8304:
			{
				float num1253 = 3f + Main.rand.NextFloat() * 6f;
				Vector2 vector154 = Vector2.UnitY.RotatedByRandom(6.2831854820251465);
				Vector2 center31 = npc.Center;
				center31 += vector154 * 25f;
				Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), center31.X, center31.Y, vector154.X * num1253, vector154.Y * num1253, 526, 0, 0f, Main.myPlayer, Main.npc[(int)npc.ai[2]].Center.X, Main.npc[(int)npc.ai[2]].Center.Y);
				break;
			}
			case 8305: Kit12RefreshPeer(c.Ints[1]); break;
			case 8306:
			{
				NPC leader = Main.npc[c.Ints[1]];
				if (leader.localAI[0] == 0f) leader.localAI[0] = 1f;
				break;
			}
			default: return;
		}
		handled = true;
	}

	private static bool Style83Setup(NPC npc)
	{
		Point[] spawnPoints = null;
		if (!CultistRitual.CheckFloor(npc.Center, out spawnPoints))
		{
			npc.life = 0;
			npc.HitEffect();
			npc.active = false;
			return false;
		}
		int num1236 = 0;
		int num1237 = 1;
		for (int num1238 = 0; num1238 < 4; num1238++)
		{
			bool flag95 = num1238 == 1 || num1238 == 2;
			int num1239 = ((!flag95) ? 379 : 438);
			int num1240 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), spawnPoints[num1238].X * 16 + 8, spawnPoints[num1238].Y * 16 - 48, num1239);
			if (flag95)
			{
				npc.localAI[num1237++] = num1240 + 1;
				Main.npc[num1240].ai[3] = -(npc.whoAmI + 1);
			}
			else
			{
				npc.ai[num1236++] = num1240 + 1;
				Main.npc[num1240].ai[3] = -(npc.whoAmI + 1);
			}
			Main.npc[num1240].netUpdate = true;
		}
		return true;
	}

	private static void Style83Tablets(NPC npc)
	{
		bool flag96 = true;
		for (int num1242 = 0; num1242 < 2; num1242++)
		{
			if (Main.npc[(int)npc.localAI[num1242 + 1] - 1].active && Main.npc[(int)npc.localAI[num1242 + 1] - 1].type == 438) flag96 = false;
			if (Main.npc[(int)npc.ai[num1242] - 1].active && Main.npc[(int)npc.ai[num1242] - 1].type == 379) flag96 = false;
		}
		if (!flag96) return;
		npc.ai[0] = -1f;
		npc.ai[1] = 0f;
		npc.ai[3] = 0f;
		int num1243 = (int)npc.Center.X / 16 + 11 * (Main.rand.Next(2) == 0).ToDirectionInt();
		int num1244 = 0;
		for (int num1245 = -5; num1245 < 12; num1245++)
		{
			int num1246 = num1243;
			int num1247 = (int)npc.Center.Y / 16 + num1245;
			if (WorldGen.SolidTile(num1246, num1247) && !Collision.SolidTiles(num1246 - 1, num1246 + 1, num1247 - 3, num1247 - 1))
			{
				num1244 = num1247;
				break;
			}
			if (num1245 == 11) num1244 = num1247;
		}
		int num1248 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), num1243 * 16 + 10, num1244 * 16 - 2, 439);
		Main.npc[num1248].direction = (Main.npc[num1248].spriteDirection = Math.Sign(npc.Center.X - (float)(num1243 * 16) - 10f));
		npc.ai[2] = num1248;
		npc.netUpdate = true;
		CultistRitual.TabletDestroyed();
		InvalidateContext();
	}
}
