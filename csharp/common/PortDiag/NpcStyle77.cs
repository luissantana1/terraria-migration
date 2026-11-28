using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent.Events;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// NPC AI style 77 (Moon Lord core), the host side of rust/crates/terraria_rs/src/npc/ai_077.rs (ids 7700..7799). The
// bodies are the pristine statements of NPC.AI_077_MoonLordCore (NPC.cs 41619).
internal static unsafe partial class NpcBridge
{
	private const int Style77PresentationLight = 7700, Style77PresentationHitEffect = 7701, Style77PresentationDeathFx = 7702, Style77PresentationDeathSound = 7703;
	private const int Style77ServiceSpawnParts = 7700, Style77ServiceRefresh = 7701, Style77ServiceClearAttacks = 7702, Style77ServiceDeathBolt = 7703, Style77ServiceCheckDead = 7704, Style77ServiceDespawn40 = 7705, Style77ServiceDespawn60 = 7706, Style77ServiceRelocate = 7707;

	static partial void PresentationStyle77(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style77PresentationLight:
				MoonlordDeathDrama.RequestLight(c.Floats[0], npc.Center);
				handled = true;
				return;
			case Style77PresentationHitEffect:
				StyleKitHitEffect(npc, ref c);
				handled = true;
				return;
			case Style77PresentationDeathSound:
				SoundEngine.PlaySound(SoundID.NPCDeath61, npc.Center);
				handled = true;
				return;
			case Style77PresentationDeathFx:
			{
				Vector2 vector3 = Utils.RandomVector2(Main.rand, -1f, 1f);
				if (vector3 != Vector2.Zero) vector3.Normalize();
				vector3 *= 20f + Main.rand.NextFloat() * 400f;
				bool flag3 = true;
				Vector2 vector4 = npc.Center + vector3;
				Point point = vector4.ToTileCoordinates();
				if (!WorldGen.InWorld(point.X, point.Y)) flag3 = false;
				if (flag3 && WorldGen.SolidTile(point.X, point.Y)) flag3 = false;
				float num4 = Main.rand.Next(6, 19);
				float num5 = MathF.PI * 2f / num4;
				float num6 = MathF.PI * 2f * Main.rand.NextFloat();
				float num7 = 1f + Main.rand.NextFloat() * 2f;
				float num8 = 1f + Main.rand.NextFloat();
				float fadeIn = 0.4f + Main.rand.NextFloat();
				int num9 = Utils.SelectRandom<int>(Main.rand, 31, 229);
				if (flag3 && !Main.dedServ)
				{
					MoonlordDeathDrama.AddExplosion(vector4);
					for (float num10 = 0f; num10 < num4 * 2f; num10++)
					{
						Dust obj = Main.dust[Dust.NewDust(vector4, 0, 0, 229)];
						obj.noGravity = true;
						obj.position = vector4;
						obj.velocity = Vector2.UnitY.RotatedBy(num6 + num5 * num10) * num7 * (Main.rand.NextFloat() * 1.6f + 1.6f);
						obj.fadeIn = fadeIn;
						obj.scale = num8;
					}
				}
				for (float num11 = 0f; num11 < npc.ai[1] / 60f; num11++)
				{
					Vector2 vector5 = Utils.RandomVector2(Main.rand, -1f, 1f);
					if (vector5 != Vector2.Zero) vector5.Normalize();
					vector5 *= 20f + Main.rand.NextFloat() * 800f;
					Vector2 vec = npc.Center + vector5;
					Point point2 = vec.ToTileCoordinates();
					bool flag4 = true;
					if (!WorldGen.InWorld(point2.X, point2.Y)) flag4 = false;
					if (flag4 && WorldGen.SolidTile(point2.X, point2.Y)) flag4 = false;
					if (flag4)
					{
						Dust obj2 = Main.dust[Dust.NewDust(vec, 0, 0, num9)];
						obj2.noGravity = true;
						obj2.position = vec;
						obj2.velocity = -Vector2.UnitY * num7 * (Main.rand.NextFloat() * 0.9f + 1.6f);
						obj2.fadeIn = fadeIn;
						obj2.scale = num8;
					}
				}
				handled = true;
				return;
			}
		}
	}

	static partial void ServiceStyle77(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style77ServiceSpawnParts:
			{
				int[] array = new int[3];
				int num = 0;
				for (int i = 0; i < 2; i++)
				{
					int num2 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X + i * 800 - 400, (int)npc.Center.Y - 100, 397, npc.whoAmI);
					Main.npc[num2].ai[2] = i;
					Main.npc[num2].netUpdate = true;
					array[num++] = num2;
				}
				int num3 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X, (int)npc.Center.Y - 400, 396, npc.whoAmI);
				Main.npc[num3].netUpdate = true;
				array[num++] = num3;
				for (int j = 0; j < 3; j++) Main.npc[array[j]].ai[3] = npc.whoAmI;
				for (int k = 0; k < 3; k++) npc.localAI[k] = array[k];
				InvalidateContext();
				handled = true;
				return;
			}
			case Style77ServiceRefresh:
				StyleKitRefreshPeers(ref c, 1, 3);
				handled = true;
				return;
			case Style77ServiceClearAttacks:
				for (int l = 0; l < 1000; l++)
				{
					Projectile projectile = Main.projectile[l];
					if (projectile.active && (projectile.type == 456 || projectile.type == 462 || projectile.type == 455 || projectile.type == 452 || projectile.type == 454)) projectile.Kill();
				}
				for (int m = 0; m < Main.maxNPCs; m++)
				{
					NPC nPC = Main.npc[m];
					if (nPC.active && nPC.type == 400)
					{
						nPC.HitEffect(0, 9999.0);
						nPC.active = false;
					}
				}
				InvalidateContext();
				handled = true;
				return;
			case Style77ServiceDeathBolt:
			{
				Vector2 vector6 = Utils.RandomVector2(Main.rand, -1f, 1f);
				if (vector6 != Vector2.Zero) vector6.Normalize();
				vector6 *= 20f + Main.rand.NextFloat() * 400f;
				bool flag5 = true;
				Vector2 vec2 = npc.Center + vector6;
				Point point3 = vec2.ToTileCoordinates();
				if (!WorldGen.InWorld(point3.X, point3.Y)) flag5 = false;
				if (flag5 && WorldGen.SolidTile(point3.X, point3.Y)) flag5 = false;
				if (flag5)
				{
					float num12 = (float)(Main.rand.Next(4) < 2).ToDirectionInt() * (MathF.PI / 8f + MathF.PI / 4f * Main.rand.NextFloat());
					Vector2 vector7 = new Vector2(0f, (0f - Main.rand.NextFloat()) * 0.5f - 0.5f).RotatedBy(num12) * 6f;
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vec2.X, vec2.Y, vector7.X, vector7.Y, 622, 0, 0f, Main.myPlayer);
				}
				handled = true;
				return;
			}
			case Style77ServiceCheckDead:
				npc.checkDead();
				InvalidateContext();
				handled = true;
				return;
			case Style77ServiceDespawn40:
			{
				for (int n = 0; n < 1000; n++)
				{
					Projectile projectile2 = Main.projectile[n];
					if (projectile2.active && (projectile2.type == 456 || projectile2.type == 462 || projectile2.type == 455 || projectile2.type == 452 || projectile2.type == 454))
					{
						projectile2.active = false;
						if (Main.netMode != 1) NetMessage.SendData(27, -1, -1, null, n);
					}
				}
				for (int num13 = 0; num13 < Main.maxNPCs; num13++)
				{
					NPC nPC2 = Main.npc[num13];
					if (nPC2.active && nPC2.type == 400)
					{
						nPC2.active = false;
						if (Main.netMode != 1) NetMessage.SendData(23, -1, -1, null, nPC2.whoAmI);
					}
				}
				for (int num14 = 0; num14 < 600; num14++)
				{
					Gore gore = Main.gore[num14];
					if (gore.active && gore.type >= 619 && gore.type <= 622) gore.active = false;
				}
				InvalidateContext();
				handled = true;
				return;
			}
			case Style77ServiceDespawn60:
			{
				for (int num15 = 0; num15 < Main.maxNPCs; num15++)
				{
					NPC nPC3 = Main.npc[num15];
					if (nPC3.active && (nPC3.type == 400 || nPC3.type == 397 || nPC3.type == 396))
					{
						nPC3.active = false;
						if (Main.netMode != 1) NetMessage.SendData(23, -1, -1, null, nPC3.whoAmI);
					}
				}
				npc.active = false;
				if (Main.netMode != 1) NetMessage.SendData(23, -1, -1, null, npc.whoAmI);
				NPC.LunarApocalypseIsUp = false;
				if (Main.netMode == 2) NetMessage.SendData(7);
				InvalidateContext();
				handled = true;
				return;
			}
			case Style77ServiceRelocate:
			{
				Vector2 vector8 = new Vector2(c.Floats[0], c.Floats[1]);
				if (Main.npc[(int)npc.localAI[0]].active)
				{
					Main.npc[(int)npc.localAI[0]].position += vector8;
					Main.npc[(int)npc.localAI[0]].netUpdate = true;
				}
				if (Main.npc[(int)npc.localAI[1]].active)
				{
					Main.npc[(int)npc.localAI[1]].position += vector8;
					Main.npc[(int)npc.localAI[1]].netUpdate = true;
				}
				if (Main.npc[(int)npc.localAI[2]].active)
				{
					Main.npc[(int)npc.localAI[2]].position += vector8;
					Main.npc[(int)npc.localAI[2]].netUpdate = true;
				}
				for (int num17 = 0; num17 < Main.maxNPCs; num17++)
				{
					NPC nPC4 = Main.npc[num17];
					if (nPC4.active && nPC4.type == 400)
					{
						nPC4.position += vector8;
						nPC4.netUpdate = true;
					}
				}
				InvalidateContext();
				handled = true;
				return;
			}
		}
	}
}
