using System;
using Microsoft.Xna.Framework;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 24 (birds): the host side of rust/crates/terraria_rs/src/npc/ai_024.rs (ids 2400..=2499). Bodies are the
// pristine `aiStyle == 24` statements that touch players, other NPCs, projectiles or world state.
internal static unsafe partial class NpcBridge
{
	private const int Style24ServicePoop = 2400, Style24ServiceTransform689 = 2401, Style24ServiceRoostScan = 2402, Style24ServiceCloudAlpha = 2403;

	static partial void PresentationStyle24(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle24(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style24ServicePoop:
				if (NPCID.Sets.BirdThatCanPoop[npc.type])
				{
					int num352 = Player.FindClosest(npc.position, npc.width, npc.height);
					float x = npc.Center.X;
					if (x >= Main.player[num352].Left.X && x <= Main.player[num352].Right.X && Main.player[num352].Top.Y > npc.Bottom.Y && Collision.CanHit(npc, Main.player[num352]) && (Main.player[num352].RollOnlyBadLuckExtreme(50) == 0 || Main.player[num352].IsThisCenx()))
					{
						npc.localAI[3] = 1f;
						Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), Main.player[num352].Center.X, npc.Center.Y, 0f, 0f, 1080, 0, 0f);
					}
				}
				break;
			case Style24ServiceTransform689:
			{
				int num353 = Player.FindClosest(npc.position, npc.width, npc.height);
				if (Vector2.Distance(npc.Center, Main.player[num353].Center) < 80f && Collision.CanHit(npc.position, npc.width, npc.height, Main.player[num353].position, Main.player[num353].width, Main.player[num353].height))
				{
					npc.Transform(317);
					InvalidateContext();
				}
				break;
			}
			case Style24ServiceRoostScan:
				if (Main.cloudAlpha == 0f && !Main.dayTime)
				{
					for (int num354 = 0; num354 < Main.maxNPCs; num354++)
					{
						if (num354 == npc.whoAmI || !Main.npc[num354].active)
						{
							continue;
						}
						if (Main.npc[num354].townNPC)
						{
							if (Math.Abs(npc.Center.X - Main.npc[num354].Center.X) < 96f)
							{
								float num355 = Main.npc[num354].Center.Y - npc.Center.Y;
								if (num355 > 32f && num355 < 320f && !Collision.CanHit(npc, Main.npc[num354]))
								{
									npc.ai[0] = 2f;
								}
							}
						}
						else if (Main.npc[num354].type == npc.type && Main.npc[num354].ai[0] != 1f && Math.Abs(npc.Center.X - Main.npc[num354].Center.X) < 320f)
						{
							npc.ai[0] = 1f;
							break;
						}
					}
				}
				break;
			case Style24ServiceCloudAlpha:
				result.FloatValue = Main.cloudAlpha;
				break;
			default:
				return;
		}
		handled = true;
	}
}
