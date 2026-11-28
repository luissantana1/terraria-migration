using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 6 (worms): the host half of rust/crates/terraria_rs/src/npc/ai_006.rs (presentation ids 600..608, service
// ids 600..612). The bodies are the pristine NPC.AI_006_Worms statements (NPC.cs 51568) for dust, sound, spawning and
// every read or write of another segment; Main.rand draws inside them happen here in the pristine order.
internal static unsafe partial class NpcBridge
{
	private const int Style6PIntro117 = 600, Style6PSound454 = 601, Style6PDust454 = 602, Style6PDust621 = 603, Style6PSpark621 = 604, Style6PBurst402 = 605, Style6PDust412 = 606, Style6PEowDig = 607, Style6PEowDust = 608;
	private const int Style6SLinks = 600, Style6SNpcCenter = 601, Style6SZones = 602, Style6SAnyCorrupt = 603, Style6SSkyblockLow = 604, Style6SWof = 605, Style6SRefreshPeers = 606,
		Style6SChain = 607, Style6SSegment = 608, Style6SDie = 609, Style6STransform = 610, Style6SStardustMark = 611, Style6SDespawnChain = 612;

	private static Action<NPC> _style6StardustMark;

	static partial void PresentationStyle6(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style6PIntro117:
			{
				SoundEngine.PlaySound(SoundID.NPCDeath13, npc.position);
				int num = c.Ints[1];
				for (int i = 0; i < 20; i++)
					Dust.NewDust(new Vector2(npc.position.X - 20f, npc.position.Y - 20f), npc.width + 40, npc.height + 40, 5, num * 8, -1f);
				break;
			}
			case Style6PSound454:
				SoundEngine.PlaySound(SoundID.Item119, npc.position);
				break;
			case Style6PDust454:
				for (int j = 0; j < 2; j++)
				{
					int num2 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 228, 0f, 0f, 100, default, 2f);
					Main.dust[num2].noGravity = true;
					Main.dust[num2].noLight = true;
				}
				break;
			case Style6PDust621:
				for (int k = 0; k < 2; k++)
					Dust.NewDust(npc.position, npc.width, npc.height, 5, 0f, 0f, 100);
				break;
			case Style6PSpark621:
				Dust.NewDust(npc.position, npc.width, npc.height, 5, 0f, 0f, 100);
				break;
			case Style6PBurst402:
				for (int l = 0; l < 50; l++)
				{
					Vector2 vector = Main.rand.NextVector2Circular(8f, 8f);
					if (Main.rand.Next(2) == 0)
					{
						int num5 = Dust.NewDust(npc.position, npc.width, npc.height, 180, 0f, 0f, 100);
						Main.dust[num5].scale += (float)Main.rand.Next(50) * 0.04f;
						Main.dust[num5].noGravity = true;
						Main.dust[num5].velocity = vector;
						Main.dust[num5].fadeIn = Main.rand.NextFloat() * 1.5f;
					}
					if (Main.rand.Next(2) == 0)
					{
						int num6 = Dust.NewDust(npc.position, npc.width, npc.height, 176, 0f, 0f, 100);
						Main.dust[num6].scale += 0.3f + (float)Main.rand.Next(50) * 0.01f;
						Main.dust[num6].noGravity = true;
						Main.dust[num6].velocity = vector;
						Main.dust[num6].fadeIn = Main.rand.NextFloat() * 1.5f;
					}
				}
				break;
			case Style6PDust412:
			{
				npc.position += npc.netOffset;
				Vector2 vector3 = npc.Center + (npc.rotation - MathF.PI / 2f).ToRotationVector2() * 8f;
				Vector2 vector4 = npc.rotation.ToRotationVector2() * 16f;
				Dust obj = Main.dust[Dust.NewDust(vector3 + vector4, 0, 0, 6, npc.velocity.X, npc.velocity.Y, 100, Color.Transparent, 1f + Main.rand.NextFloat() * 3f)];
				obj.noGravity = true;
				obj.noLight = true;
				obj.position -= new Vector2(4f);
				obj.fadeIn = 1f;
				obj.velocity = Vector2.Zero;
				Dust obj2 = Main.dust[Dust.NewDust(vector3 - vector4, 0, 0, 6, npc.velocity.X, npc.velocity.Y, 100, Color.Transparent, 1f + Main.rand.NextFloat() * 3f)];
				obj2.noGravity = true;
				obj2.noLight = true;
				obj2.position -= new Vector2(4f);
				obj2.fadeIn = 1f;
				obj2.velocity = Vector2.Zero;
				npc.position -= npc.netOffset;
				break;
			}
			case Style6PEowDig:
				SoundEngine.PlaySound(SoundID.EOWDiggin, c.Ints[1], c.Ints[2]);
				break;
			case Style6PEowDust:
				for (int num75 = 0; num75 < 2; num75++)
				{
					int num76 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 14, 0f, 0f, 100, default, 2f);
					Main.dust[num76].noGravity = true;
					Main.dust[num76].noLight = true;
				}
				break;
			default:
				return;
		}
		handled = true;
	}

	/// The low nibble of S_LINKS for one index: 1 in range, 2 active, 4 same aiStyle as `npc`.
	private static int Style6LinkBits(NPC npc, int index)
	{
		if (index < 0 || index >= Main.npc.Length || Main.npc[index] == null) return 0;
		NPC other = Main.npc[index];
		return 1 | (other.active ? 2 : 0) | (other.aiStyle == npc.aiStyle ? 4 : 0);
	}

	private static int Style6ChainSegmentType(int type, int n, int count)
	{
		switch (type)
		{
			case 87:
				switch (n)
				{
					case 1: case 8: return 88;
					case 11: return 90;
					case 12: return 91;
					case 13: return 92;
					default: return 89;
				}
			case 454:
				if ((n - 2) % 4 == 0 && n < 26) return 455;
				switch (n)
				{
					case 27: return 457;
					case 28: return 458;
					case 29: return 459;
					default: return 456;
				}
			case 513: return n == count - 1 ? 515 : 514;
			case 510: return n == count - 1 ? 512 : 511;
			case 621: return n == count - 1 ? 623 : 622;
			default: return n == count - 1 ? 414 : 413; // 412
		}
	}

	static partial void ServiceStyle6(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style6SLinks:
			{
				result.IntValue = Style6LinkBits(npc, c.Ints[1]) | (Style6LinkBits(npc, c.Ints[2]) << 4);
				int i2 = c.Ints[2];
				result.FloatValue = i2 >= 0 && i2 < Main.npc.Length && Main.npc[i2] != null ? Main.npc[i2].alpha : 0f;
				break;
			}
			case Style6SNpcCenter:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.npc.Length || Main.npc[i] == null) return;
				Vector2 center = Main.npc[i].Center;
				result.FloatValue = center.X;
				float cy = center.Y;
				result.IntValue = *(int*)&cy;
				break;
			}
			case Style6SZones:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.player.Length || Main.player[i] == null) return;
				Player p = Main.player[i];
				result.IntValue = (p.ZoneUndergroundDesert ? 1 : 0) | (p.ZoneSandstorm ? 2 : 0) | (p.ZoneCorrupt ? 4 : 0) | (p.ZoneCrimson ? 8 : 0);
				break;
			}
			case Style6SAnyCorrupt:
			{
				bool any = false;
				for (int num69 = 0; num69 < 255; num69++)
				{
					if (Main.player[num69].active && !Main.player[num69].dead && Main.player[num69].ZoneCorrupt) any = true;
				}
				result.BoolValue = B(any);
				break;
			}
			case Style6SSkyblockLow:
				result.BoolValue = B(WorldGen.Skyblock.lowTiles);
				break;
			case Style6SWof:
				if (Main.wofNPCIndex >= 0)
				{
					result.BoolValue = 1;
					result.FloatValue = (float)Main.npc[Main.wofNPCIndex].life / (float)Main.npc[Main.wofNPCIndex].lifeMax;
				}
				break;
			case Style6SRefreshPeers:
				for (int i = 0; i < NpcSlots; i++) PackPeer(Main.npc[i], i, ref _peers[i]);
				break;
			case Style6SChain:
			{
				int count = c.Ints[1];
				int prev = npc.whoAmI;
				for (int n = 0; n < count; n++)
				{
					int segment = Style6ChainSegmentType(npc.type, n, count);
					int num = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)(npc.position.X + (float)(npc.width / 2)), (int)(npc.position.Y + (float)npc.height), segment, npc.whoAmI);
					Main.npc[num].ai[3] = npc.whoAmI;
					Main.npc[num].realLife = npc.whoAmI;
					Main.npc[num].ai[1] = prev;
					Main.npc[num].CopyInteractions(npc);
					Main.npc[prev].ai[0] = num;
					NetMessage.SendData(23, -1, -1, null, num);
					prev = num;
				}
				InvalidateContext();
				break;
			}
			case Style6SSegment:
			{
				npc.ai[0] = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)(npc.position.X + (float)(npc.width / 2)), (int)(npc.position.Y + (float)npc.height), c.Ints[1], npc.whoAmI);
				Main.npc[(int)npc.ai[0]].CopyInteractions(npc);
				if (npc.type < 13 || npc.type > 15)
				{
					Main.npc[(int)npc.ai[0]].ai[3] = npc.ai[3];
					Main.npc[(int)npc.ai[0]].realLife = npc.realLife;
				}
				Main.npc[(int)npc.ai[0]].ai[1] = npc.whoAmI;
				Main.npc[(int)npc.ai[0]].ai[2] = npc.ai[2] - 1f;
				npc.netUpdate = true;
				InvalidateContext();
				break;
			}
			case Style6SDie:
				if (c.Ints[1] != 0) NPCDamageTracker.AddDamageToLastAttack(npc, npc.life);
				npc.life = 0;
				npc.HitEffect();
				npc.checkDead();
				npc.active = false;
				NetMessage.SendData(28, -1, -1, null, npc.whoAmI, -1f);
				InvalidateContext();
				break;
			case Style6STransform:
				npc.Transform(c.Ints[1], c.Floats[0], c.Floats[1]);
				InvalidateContext();
				break;
			case Style6SStardustMark:
				if (_style6StardustMark == null)
				{
					MethodInfo method = typeof(NPC).GetMethod("SpawnStardustMark_StardustWorm", BindingFlags.Instance | BindingFlags.NonPublic);
					_style6StardustMark = (Action<NPC>)Delegate.CreateDelegate(typeof(Action<NPC>), method);
				}
				_style6StardustMark(npc);
				InvalidateContext();
				break;
			case Style6SDespawnChain:
			{
				npc.active = false;
				int num70 = (int)npc.ai[0];
				while (num70 > 0 && num70 < Main.maxNPCs && Main.npc[num70].active && Main.npc[num70].aiStyle == npc.aiStyle)
				{
					int num71 = (int)Main.npc[num70].ai[0];
					Main.npc[num70].active = false;
					npc.life = 0;
					if (Main.netMode == 2) NetMessage.SendData(23, -1, -1, null, num70);
					num70 = num71;
				}
				if (Main.netMode == 2) NetMessage.SendData(23, -1, -1, null, npc.whoAmI);
				InvalidateContext();
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
