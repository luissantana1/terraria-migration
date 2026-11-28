using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 102 (sand elemental): the host half of rust/crates/terraria_rs/src/npc/ai_102.rs (presentation ids
// 10200..10201, service id 10200). Bodies are the pristine NPC.AI() statements (NPC.cs 40583); the draws inside them
// happen here in the pristine order.
internal static unsafe partial class NpcBridge
{
	private const int Style102PHoverDust = 10200, Style102PTrailDust = 10201, Style102SSummon = 10200;

	static partial void PresentationStyle102(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style102PHoverDust:
			{
				// position already includes netOffset (shifted natively before this command).
				Vector2 vector211 = npc.BottomLeft + new Vector2(0f, -12f);
				Vector2 bottomRight = npc.BottomRight;
				Vector2 vector212 = new Vector2(-npc.spriteDirection * 10, -4f);
				Color color = new Color(222, 108, 48) * 0.7f;
				float num1472 = -0.3f + MathHelper.Max(npc.velocity.Y * 2f, 0f);
				for (int num1473 = 0; num1473 < 2; num1473++)
				{
					if (Main.rand.Next(2) != 0)
					{
						Dust dust24 = Main.dust[Dust.NewDust(npc.Bottom, 0, 0, 268)];
						dust24.position = new Vector2(MathHelper.Lerp(vector211.X, bottomRight.X, Main.rand.NextFloat()), MathHelper.Lerp(vector211.Y, bottomRight.Y, Main.rand.NextFloat())) + vector212;
						if (num1473 == 1)
						{
							dust24.position = npc.Bottom + Utils.RandomVector2(Main.rand, -6f, 6f);
						}
						dust24.color = color;
						dust24.scale = 0.8f;
						dust24.velocity.Y += num1472;
						dust24.velocity.X += (float)npc.spriteDirection * 0.2f;
					}
				}
				break;
			}
			case Style102PTrailDust:
			{
				Vector2 vector214 = npc.Center + Vector2.UnitX * npc.direction * 50f - Vector2.UnitY * 6f;
				List<Vector2> list2 = new List<Vector2>();
				for (int num1476 = 0; num1476 < 1000; num1476++)
				{
					Projectile projectile3 = Main.projectile[num1476];
					if (projectile3.active && projectile3.type == 658)
					{
						list2.Add(projectile3.Center);
					}
				}
				Vector2 vector217 = new Vector2(0f, 1500f);
				float num1477 = (npc.ai[0] - 54f) / 30f;
				if (num1477 < 0.95f && num1477 >= 0f)
				{
					foreach (Vector2 item3 in list2)
					{
						Vector2 value4 = Vector2.CatmullRom(vector214 + vector217, vector214, item3, item3 + vector217, num1477);
						Vector2 value5 = Vector2.CatmullRom(vector214 + vector217, vector214, item3, item3 + vector217, num1477 + 0.05f);
						float num1479 = 2f;
						if (Vector2.Distance(value4, value5) > 5f)
						{
							num1479 = 3f;
						}
						if (Vector2.Distance(value4, value5) > 10f)
						{
							num1479 = 4f;
						}
						for (float num1480 = 0f; num1480 < num1479; num1480++)
						{
							Dust dust25 = Main.dust[Dust.NewDust(vector214, 0, 0, 269)];
							dust25.position = Vector2.Lerp(value4, value5, num1480 / num1479) + Utils.RandomVector2(Main.rand, -2f, 2f);
							dust25.noLight = true;
							dust25.scale = 0.3f + num1477;
						}
					}
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle102(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style102SSummon) return;
		List<Point> list = new List<Point>();
		Vector2 vector215 = Main.player[npc.target].Center + new Vector2(Main.player[npc.target].velocity.X * 30f, 0f);
		if (npc.Distance(vector215) < 900f)
		{
			Point point11 = vector215.ToTileCoordinates();
			for (int num1474 = 0; num1474 < 1000; num1474++)
			{
				if (list.Count >= 3)
				{
					break;
				}
				bool flag119 = false;
				int num1475 = Main.rand.Next(point11.X - 30, point11.X + 30 + 1);
				foreach (Point item in list)
				{
					if (Math.Abs(item.X - num1475) < 10)
					{
						flag119 = true;
						break;
					}
				}
				if (!flag119)
				{
					int startY = point11.Y - 20;
					Collision.ExpandVertically(num1475, startY, out var _, out var bottomY, 1, 51);
					if (StrayMethods.CanSpawnSandstormHostile(new Vector2(num1475, bottomY - 15) * 16f, 15, 15))
					{
						list.Add(new Point(num1475, bottomY - 15));
					}
				}
			}
			foreach (Point item2 in list)
			{
				Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), item2.X * 16, item2.Y * 16, 0f, 0f, 658, 0, 0f, Main.myPlayer);
			}
		}
		else
		{
			npc.ai[0] = -200f;
			npc.netUpdate = true;
		}
		handled = true;
	}
}
