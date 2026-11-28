using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// NPC AI style 5 (N28-004), the host side of rust/crates/terraria_rs/src/npc/ai_005.rs (ids 500..=599). The bodies are
// the pristine statements of AI_005_EaterOfSouls (NPC.cs 50840) for the parts that touch dust, light, sound, other
// entities or spawning.
internal static unsafe partial class NpcBridge
{
	private const int Style5PresentationSquidBurst = 500, Style5PresentationSquidFade = 501, Style5PresentationProbeLight = 502, Style5PresentationSquidDust = 503, Style5PresentationTrailDust = 504, Style5PresentationPlainDust = 505, Style5PresentationStingerSound = 506;
	private const int Style5ServiceTargetNonBees = 500, Style5ServiceMechQueenUp = 501, Style5ServiceProbeRide = 502, Style5ServiceProbeLaser = 503, Style5ServicePlayerIdle = 504, Style5ServiceStinger = 505, Style5ServiceAnyEow = 506;

	static partial void PresentationStyle5(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style5PresentationSquidBurst:
				for (int i = 0; i < 35; i++)
				{
					Dust dust = Dust.NewDustDirect(npc.position, npc.width, npc.height, 5);
					dust.velocity *= 1f;
					dust.scale = 1f + Main.rand.NextFloat() * 0.5f;
					dust.fadeIn = 1.5f + Main.rand.NextFloat() * 0.5f;
					dust.velocity += npc.velocity * 0.5f;
				}
				break;
			case Style5PresentationSquidFade:
				for (int j = 0; j < 2; j++)
				{
					Dust dust2 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 5);
					dust2.velocity *= 1f;
					dust2.scale = 1f + Main.rand.NextFloat() * 0.5f;
					dust2.fadeIn = 1.5f + Main.rand.NextFloat() * 0.5f;
					dust2.velocity += npc.velocity * 0.3f;
				}
				break;
			case Style5PresentationProbeLight:
			{
				int num13 = (int)npc.position.X + npc.width / 2;
				int num14 = (int)npc.position.Y + npc.height / 2;
				num13 /= 16;
				num14 /= 16;
				if (WorldGen.InWorld(num13, num14) && !WorldGen.SolidTile(num13, num14))
					Lighting.AddLight((int)((npc.position.X + (float)(npc.width / 2)) / 16f), (int)((npc.position.Y + (float)(npc.height / 2)) / 16f), 0.3f, 0.1f, 0.05f);
				break;
			}
			case Style5PresentationSquidDust:
			{
				int num16 = Dust.NewDust(npc.position, npc.width, npc.height, 5, npc.velocity.X * 0.2f, npc.velocity.Y * 0.2f, 100);
				Main.dust[num16].velocity *= 0.5f;
				break;
			}
			case Style5PresentationTrailDust:
			{
				int num18 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + (float)npc.height * 0.25f), npc.width, (int)((float)npc.height * 0.5f), c.Ints[1], npc.velocity.X, 2f, 75, npc.color, npc.scale);
				Main.dust[num18].velocity.X *= 0.5f;
				Main.dust[num18].velocity.Y *= 0.1f;
				break;
			}
			case Style5PresentationPlainDust:
			{
				int num19 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + (float)npc.height * 0.25f), npc.width, (int)((float)npc.height * 0.5f), 5, npc.velocity.X, 2f);
				Main.dust[num19].velocity.X *= 0.5f;
				Main.dust[num19].velocity.Y *= 0.1f;
				break;
			}
			case Style5PresentationStingerSound:
				SoundEngine.PlaySound(SoundID.Item17, npc.position);
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle5(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style5ServiceTargetNonBees:
			{
				NPCUtils.TargetClosestNonBees(npc);
				// The native side reads an NPC target from the peer table, packed at the start of the tick: refresh its row.
				int t = npc.target - 300;
				if (npc.target >= 300 && t < NpcSlots && Main.npc[t] != null) PackPeer(Main.npc[t], t, ref PeerRow(t));
				break;
			}
			case Style5ServiceMechQueenUp:
				result.BoolValue = B(NPC.IsMechQueenUp);
				break;
			case Style5ServiceProbeRide:
			{
				NPC nPC = Main.npc[NPC.mechQueen];
				Vector2 vector2 = new Vector2(26f * npc.ai[3], 0f);
				int num9 = (int)npc.ai[2];
				if (num9 < 0 || num9 >= Main.maxNPCs)
				{
					num9 = NPC.FindFirstNPC(134);
					npc.ai[2] = num9;
					npc.netUpdate = true;
				}
				if (num9 > -1)
				{
					NPC nPC2 = Main.npc[num9];
					if (!nPC2.active || nPC2.type != 134)
					{
						npc.dontTakeDamage = false;
						if (npc.ai[3] > 0f) npc.netUpdate = true;
						npc.ai[3] = 0f;
					}
					else
					{
						Vector2 spinningpoint = nPC2.Center + vector2;
						spinningpoint = spinningpoint.RotatedBy(nPC2.rotation, nPC2.Center);
						npc.Center = spinningpoint;
						npc.velocity = nPC.velocity;
						npc.dontTakeDamage = true;
					}
				}
				else
				{
					npc.dontTakeDamage = false;
					if (npc.ai[3] > 0f) npc.netUpdate = true;
					npc.ai[3] = 0f;
				}
				break;
			}
			case Style5ServiceProbeLaser:
			{
				int attackDamage_ForProjectiles = npc.GetAttackDamage_ForProjectiles(25f, 22f);
				Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], 84, attackDamage_ForProjectiles, 0f, Main.myPlayer);
				break;
			}
			case Style5ServicePlayerIdle:
			{
				Player player2 = Main.player[npc.target];
				result.BoolValue = B(player2 != null && player2.stealth == 0f && player2.itemAnimation == 0);
				break;
			}
			case Style5ServiceStinger:
			{
				int num26 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], (short)55, c.Ints[1], 0f, Main.myPlayer);
				Main.projectile[num26].timeLeft = 300;
				break;
			}
			case Style5ServiceAnyEow:
				result.BoolValue = B(NPC.AnyNPCs(13));
				break;
			default:
				return;
		}
		handled = true;
	}
}
