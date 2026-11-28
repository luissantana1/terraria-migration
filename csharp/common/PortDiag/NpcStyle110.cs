using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using ReLogic.Utilities;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// NPC AI style 110 (Betsy): the host half of rust/crates/terraria_rs/src/npc/ai_110.rs (presentation ids
// 11000..11004, service ids 11000..11003). Bodies are the pristine NPC.AI_110_Betsy statements (NPC.cs 62568); the
// draws inside them happen here in the pristine order.
internal static unsafe partial class NpcBridge
{
	private const int Style110PGust = 11000, Style110PBreathFollow = 11001, Style110PSpin = 11002, Style110PScream = 11003, Style110PStomp = 11004;
	private const int Style110STarget = 11000, Style110SBreath = 11001, Style110SSummon = 11002, Style110SSoundCheck = 11003;

	static partial void PresentationStyle110(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style110PGust:
				SoundEngine.PlayTrackedSound(SoundID.DD2_BetsyWindAttack, npc.Center);
				break;
			case Style110PBreathFollow:
			{
				ActiveSound activeSound = SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[2]));
				if (activeSound != null) activeSound.Position = npc.Center;
				break;
			}
			case Style110PSpin:
				SoundEngine.PlayTrackedSound(SoundID.DD2_BetsyFlyingCircleAttack, npc.Center);
				break;
			case Style110PScream:
				SoundEngine.PlayTrackedSound(SoundID.DD2_BetsyScream, npc.Center);
				break;
			case Style110PStomp:
			{
				Point point = npc.Center.ToTileCoordinates();
				int num40 = 30;
				int num41 = 35;
				int num42 = 4;
				for (int i = point.X - num40; i <= point.X + num40; i++)
				{
					bool flag = false;
					for (int j = point.Y - num41 / 3; j < point.Y + num41; j++)
					{
						Tile tileSafely = Framing.GetTileSafely(i, j);
						bool flag2 = tileSafely.active() && Main.tileSolid[tileSafely.type] && !Main.tileFrameImportant[tileSafely.type];
						if (flag & flag2)
						{
							int num43 = WorldGen.KillTile_GetTileDustAmount(fail: true, tileSafely);
							for (int k = 0; k < num43; k++)
							{
								Dust obj = Main.dust[WorldGen.KillTile_MakeTileDust(i, j, tileSafely)];
								obj.velocity.Y -= 3f + (float)num42 * 1.5f;
								obj.velocity.Y *= Main.rand.NextFloat();
								obj.scale += (float)num42 * 0.03f;
							}
							for (int l = 0; l < num43 - 1; l++)
							{
								Dust obj2 = Main.dust[WorldGen.KillTile_MakeTileDust(i, j, tileSafely)];
								obj2.velocity.Y -= 1f + (float)num42;
								obj2.velocity.Y *= Main.rand.NextFloat();
							}
							if (num43 > 0 && Main.rand.Next(3) != 0)
							{
								float num44 = Math.Abs(point.X - i) / (num40 / 2);
								Gore gore = Gore.NewGoreDirect(npc.position, Vector2.Zero, 61 + Main.rand.Next(3), 1f - (float)num42 * 0.15f + num44 * 0.5f);
								gore.velocity.Y -= 0.1f + (float)num42 * 0.5f + num44 * (float)num42 * 1f;
								gore.velocity.Y *= Main.rand.NextFloat();
								gore.position = new Vector2(i * 16 + 20, j * 16 + 20);
							}
						}
						flag = !flag2;
					}
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle110(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style110STarget:
			{
				NPCUtils.TargetClosestBetsy(npc, faceTarget: false);
				// GetTargetData reads an NPC target from the peer table: refresh its row.
				int t = npc.target - 300;
				if (npc.target >= 300 && t < NpcSlots && Main.npc[t] != null) PackPeer(Main.npc[t], t, ref PeerRow(t));
				break;
			}
			case Style110SBreath:
			{
				if (Main.netMode != 1)
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center, npc.velocity, 687, 35, 0f, Main.myPlayer, 0f, npc.whoAmI);
				float[] array = npc.localAI;
				SlotId val = SoundEngine.PlayTrackedSound(SoundID.DD2_BetsyFlameBreath, npc.Center);
				array[2] = val.ToFloat();
				break;
			}
			case Style110SSummon:
			{
				if (NPC.CountNPCS(560) > 4) break;
				NPCAimedTarget targetData = npc.GetTargetData();
				for (int m = 0; m < 1; m++)
				{
					Vector2 vector8 = npc.Center + (MathF.PI * 2f * Main.rand.NextFloat()).ToRotationVector2() * new Vector2(2f, 1f) * 300f * (0.6f + Main.rand.NextFloat() * 0.4f);
					if (Vector2.Distance(vector8, targetData.Center) > 100f)
					{
						Point point2 = vector8.ToPoint();
						NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), point2.X, point2.Y, 560, npc.whoAmI);
						SoundEngine.PlayTrackedSound(SoundID.DD2_BetsySummon, vector8);
					}
				}
				List<NPC> list = new List<NPC>();
				for (int n = 0; n < Main.maxNPCs; n++)
				{
					NPC nPC = Main.npc[n];
					if (nPC.active && nPC.type == 549) list.Add(nPC);
				}
				if (list.Count > 0)
				{
					for (int num45 = 0; num45 < 3; num45++)
					{
						NPC nPC2 = list[Main.rand.Next(list.Count)];
						Point point3 = nPC2.Center.ToPoint();
						NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), point3.X, point3.Y, 560);
						SoundEngine.PlayTrackedSound(SoundID.DD2_BetsySummon, nPC2.Center);
					}
				}
				InvalidateContext();
				break;
			}
			case Style110SSoundCheck:
				if (SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[2])) == null)
				{
					float[] array2 = npc.localAI;
					SlotId val = SlotId.Invalid;
					array2[2] = val.ToFloat();
				}
				break;
			default:
				return;
		}
		handled = true;
	}
}
