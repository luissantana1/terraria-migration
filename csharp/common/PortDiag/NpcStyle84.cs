using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// NPC AI style 84 (Lunatic Cultist and its clones), the host side of rust/crates/terraria_rs/src/npc/ai_084.rs (ids
// 8400..8499). The bodies are the pristine statements of NPC.AI_084_LunaticCultist (NPC.cs 65223) for the parts that
// touch other NPCs, projectiles or the network; `this` is `npc`, and the `player` / `center` locals come from the
// native side (the pristine method does not re-read them after its target check).
internal static unsafe partial class NpcBridge
{
	private const int Style84PresentationHitEffect = 8400;
	private const int Style84ServiceRefresh = 8400, Style84ServiceRitualInterrupt = 8401, Style84ServiceParentHit = 8402, Style84ServiceGiveUp = 8403, Style84ServiceFanOut = 8404, Style84ServiceCloneVolley = 8405, Style84ServiceOwnShot = 8406, Style84ServiceRitual = 8407, Style84ServiceRitualFace = 8408, Style84ServiceAncientLights = 8409, Style84ServiceAncientDoom = 8410;

	private static List<int> Style84Clones(NPC npc)
	{
		List<int> list = new List<int>();
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			if (Main.npc[i].active && Main.npc[i].type == 440 && Main.npc[i].ai[3] == (float)npc.whoAmI) list.Add(i);
		}
		return list;
	}

	static partial void PresentationStyle84(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style84PresentationHitEffect) return;
		StyleKitHitEffect(npc, ref c);
		handled = true;
	}

	static partial void ServiceStyle84(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style84ServiceRefresh:
				StyleKitRefreshPeers(ref c, 1, 1);
				handled = true;
				return;
			case Style84ServiceRitualInterrupt:
			{
				List<int> list = Style84Clones(npc);
				int num9 = 10;
				if (Main.expertMode) num9 = 3;
				foreach (int item in list)
				{
					NPC nPC = Main.npc[item];
					if (nPC.localAI[1] == npc.localAI[1] && num9 > 0)
					{
						num9--;
						nPC.life = 0;
						nPC.HitEffect();
						nPC.active = false;
						if (Main.netMode != 1) NetMessage.SendData(23, -1, -1, null, item);
					}
					else if (num9 > 0)
					{
						num9--;
						nPC.life = 0;
						nPC.HitEffect();
						nPC.active = false;
					}
				}
				if (((ProjectileKey)npc.ai[2]).TryGetActive(490, out var proj))
				{
					proj.ai[1] = -1f;
					proj.netUpdate = true;
				}
				InvalidateContext();
				handled = true;
				return;
			}
			case Style84ServiceParentHit:
			{
				NPC obj = Main.npc[(int)npc.ai[3]];
				obj.ai[0] = 6f;
				obj.ai[1] = 0f;
				obj.netUpdate = true;
				InvalidateContext();
				handled = true;
				return;
			}
			case Style84ServiceGiveUp:
			{
				npc.life = 0;
				npc.HitEffect();
				npc.active = false;
				if (Main.netMode != 1) NetMessage.SendData(28, -1, -1, null, npc.whoAmI, -1f);
				new List<int>().Add(npc.whoAmI);
				for (int j = 0; j < Main.maxNPCs; j++)
				{
					if (Main.npc[j].active && Main.npc[j].type == 440 && Main.npc[j].ai[3] == (float)npc.whoAmI)
					{
						Main.npc[j].life = 0;
						Main.npc[j].HitEffect();
						Main.npc[j].active = false;
						if (Main.netMode != 1) NetMessage.SendData(28, -1, -1, null, npc.whoAmI, -1f);
					}
				}
				InvalidateContext();
				handled = true;
				return;
			}
			case Style84ServiceFanOut:
			{
				Player player = Main.player[c.Ints[1]];
				Vector2 center = new Vector2(c.Floats[0], c.Floats[1]);
				float num14 = (float)Math.Ceiling((player.Center + new Vector2(0f, -100f) - center).Length() / 50f);
				if (num14 == 0f) num14 = 1f;
				List<int> list2 = new List<int>();
				int num15 = 0;
				list2.Add(npc.whoAmI);
				for (int k = 0; k < Main.maxNPCs; k++)
				{
					if (Main.npc[k].active && Main.npc[k].type == 440 && Main.npc[k].ai[3] == (float)npc.whoAmI) list2.Add(k);
				}
				bool flag5 = list2.Count % 2 == 0;
				foreach (int item2 in list2)
				{
					NPC nPC2 = Main.npc[item2];
					Vector2 center2 = nPC2.Center;
					float num16 = (float)((num15 + flag5.ToInt() + 1) / 2) * (MathF.PI * 2f) * 0.4f / (float)list2.Count;
					if (num15 % 2 == 1) num16 *= -1f;
					if (list2.Count == 1) num16 = 0f;
					Vector2 vector = new Vector2(0f, -1f).RotatedBy(num16) * new Vector2(300f, 200f);
					Vector2 vector2 = player.Center + vector - center2;
					nPC2.ai[0] = 1f;
					nPC2.ai[1] = num14 * 2f;
					nPC2.velocity = vector2 / num14;
					if (npc.whoAmI >= nPC2.whoAmI) nPC2.position -= nPC2.velocity;
					nPC2.netUpdate = true;
					num15++;
				}
				InvalidateContext();
				handled = true;
				return;
			}
			case Style84ServiceCloneVolley:
			{
				Player player = Main.player[c.Ints[4]];
				int shots = c.Ints[1];
				double spread = c.Ints[2] == 0 ? 0.5235987901687622 : 1.2566370964050293;
				foreach (int item3 in Style84Clones(npc))
				{
					NPC nPC3 = Main.npc[item3];
					Vector2 center3 = nPC3.Center;
					int num17 = Math.Sign(player.Center.X - center3.X);
					if (num17 != 0) nPC3.direction = (nPC3.spriteDirection = num17);
					if (Main.netMode != 1)
					{
						Vector2 vec = Vector2.Normalize(player.Center - center3 + player.velocity * 20f);
						if (vec.HasNaNs()) vec = new Vector2(npc.direction, 0f);
						Vector2 vector3 = center3 + new Vector2(npc.direction * 30, 12f);
						for (int m = 0; (float)m < (float)shots; m++)
						{
							Vector2 spinninpoint = vec * (6f + (float)Main.rand.NextDouble() * 4f);
							spinninpoint = spinninpoint.RotatedByRandom(spread);
							Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vector3.X, vector3.Y, spinninpoint.X, spinninpoint.Y, 468, 18, 0f, Main.myPlayer);
						}
					}
				}
				InvalidateContext();
				handled = true;
				return;
			}
			case Style84ServiceOwnShot:
				Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], c.Ints[1], npc.GetAttackDamage_ForProjectiles(c.Floats[4], c.Floats[5]), 0f, Main.myPlayer, c.Floats[6], c.Floats[7]);
				handled = true;
				return;
			case Style84ServiceRitual:
			{
				Player player = Main.player[c.Ints[1]];
				Vector2 spinningpoint = new Vector2(180f, 0f);
				List<int> list6 = Style84Clones(npc);
				int num28 = 6 - list6.Count;
				if (num28 > 2) num28 = 2;
				int num29 = list6.Count + num28 + 1;
				float[] array = new float[num29];
				for (int num30 = 0; num30 < array.Length; num30++)
				{
					array[num30] = Vector2.Distance(npc.Center + spinningpoint.RotatedBy((float)num30 * (MathF.PI * 2f) / (float)num29 - MathF.PI / 2f), player.Center);
				}
				int num31 = 0;
				for (int num32 = 1; num32 < array.Length; num32++)
				{
					if (array[num31] > array[num32]) num31 = num32;
				}
				num31 = ((num31 >= num29 / 2) ? (num31 - num29 / 2) : (num31 + num29 / 2));
				int num33 = num28;
				for (int num34 = 0; num34 < array.Length; num34++)
				{
					if (num31 != num34)
					{
						Vector2 center6 = npc.Center + spinningpoint.RotatedBy((float)num34 * (MathF.PI * 2f) / (float)num29 - MathF.PI / 2f);
						if (num33-- > 0)
						{
							int num35 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)center6.X, (int)center6.Y + npc.height / 2, 440, npc.whoAmI);
							Main.npc[num35].ai[3] = npc.whoAmI;
							Main.npc[num35].netUpdate = true;
							Main.npc[num35].localAI[1] = npc.localAI[1];
						}
						else
						{
							int num36 = list6[-num33 - 1];
							Main.npc[num36].Center = center6;
							NetMessage.SendData(23, -1, -1, null, num36);
						}
					}
				}
				int num37 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X, npc.Center.Y, 0f, 0f, 490, 0, 0f, Main.myPlayer, 0f, npc.whoAmI);
				npc.ai[2] = Main.projectile[num37].key;
				npc.Center += spinningpoint.RotatedBy((float)num31 * (MathF.PI * 2f) / (float)num29 - MathF.PI / 2f);
				npc.netUpdate = true;
				list6.Clear();
				InvalidateContext();
				handled = true;
				return;
			}
			case Style84ServiceRitualFace:
			{
				bool flag2 = npc.type == 439;
				if (((ProjectileKey)(flag2 ? npc : Main.npc[(int)npc.ai[3]]).ai[2]).TryGetActive(490, out var proj2))
				{
					Vector2 vector10 = proj2.Center;
					vector10 -= npc.Center;
					if (vector10 == Vector2.Zero) vector10 = -Vector2.UnitY;
					vector10.Normalize();
					if (Math.Abs(vector10.Y) < 0.77f) npc.localAI[2] = 11f;
					else if (vector10.Y < 0f) npc.localAI[2] = 12f;
					else npc.localAI[2] = 10f;
					int num38 = Math.Sign(vector10.X);
					if (num38 != 0) npc.direction = (npc.spriteDirection = num38);
				}
				handled = true;
				return;
			}
			case Style84ServiceAncientLights:
			{
				Player player = Main.player[c.Ints[1]];
				Vector2 center = new Vector2(c.Floats[0], c.Floats[1]);
				Vector2 vec3 = Vector2.Normalize(player.Center - center + player.velocity * 20f);
				if (vec3.HasNaNs()) vec3 = new Vector2(npc.direction, 0f);
				Vector2 vector13 = npc.Center + new Vector2(npc.direction * 30, 12f);
				float num45 = 8f;
				float num46 = MathF.PI * 2f / 25f;
				for (int num47 = 0; (float)num47 < 5f; num47++)
				{
					Vector2 spinningpoint2 = vec3 * num45;
					spinningpoint2 = spinningpoint2.RotatedBy(num46 * (float)num47 - (MathF.PI * 2f / 5f - num46) / 2f);
					float ai = (Main.rand.NextFloat() - 0.5f) * 0.3f * (MathF.PI * 2f) / 60f;
					int num48 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)vector13.X, (int)vector13.Y + 7, 522, 0, 0f, ai, spinningpoint2.X, spinningpoint2.Y);
					Main.npc[num48].velocity = spinningpoint2;
					Main.npc[num48].netUpdate = true;
				}
				InvalidateContext();
				handled = true;
				return;
			}
			case Style84ServiceAncientDoom:
			{
				List<int> list8 = Style84Clones(npc);
				int num50 = list8.Count + 1;
				if (num50 > 3) num50 = 3;
				for (int num52 = 0; num52 < num50; num52++)
				{
					Point point = npc.Center.ToTileCoordinates();
					Point point2 = Main.player[npc.target].Center.ToTileCoordinates();
					Vector2 vector14 = Main.player[npc.target].Center - npc.Center;
					int num53 = 20;
					int num54 = 3;
					int num55 = 7;
					int num56 = 2;
					int num57 = 0;
					bool flag6 = false;
					if (vector14.Length() > 2000f) flag6 = true;
					while (!flag6 && num57 < 100)
					{
						num57++;
						int num58 = Main.rand.Next(point2.X - num53, point2.X + num53 + 1);
						int num59 = Main.rand.Next(point2.Y - num53, point2.Y + num53 + 1);
						if ((num59 < point2.Y - num55 || num59 > point2.Y + num55 || num58 < point2.X - num55 || num58 > point2.X + num55) && (num59 < point.Y - num54 || num59 > point.Y + num54 || num58 < point.X - num54 || num58 > point.X + num54) && !Main.tile[num58, num59].nactive())
						{
							bool flag7 = true;
							if (flag7 && Collision.SolidTiles(num58 - num56, num58 + num56, num59 - num56, num59 + num56)) flag7 = false;
							if (flag7)
							{
								NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), num58 * 16 + 8, num59 * 16 + 8, 523, 0, npc.whoAmI);
								flag6 = true;
								break;
							}
						}
					}
				}
				InvalidateContext();
				handled = true;
				return;
			}
		}
	}
}
