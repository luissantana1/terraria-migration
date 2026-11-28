using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 93 (Flying Dutchman): the host half of rust/crates/terraria_rs/src/npc/ai_093.rs. Presentation id 9300,
// service ids 9300..9301 (the style 93 block of npc.rs). Bodies are the pristine aiStyle 93 code.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle93(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 9300 || id > 9399) return;
		switch (id)
		{
			case 9300:
				for (int num1367 = 0; num1367 < 2; num1367++)
				{
					if (Main.rand.Next(2) != 0)
					{
						Vector2 vector192 = new Vector2((Main.rand.NextFloat() - 0.5f) * (float)(npc.width - 70), (Main.rand.NextFloat() - 0.5f) * 20f + (float)(npc.height / 2) + 10f).RotatedBy(npc.rotation);
						Dust dust8 = Main.dust[Dust.NewDust(npc.Center, 0, 0, 228)];
						dust8.position = npc.Center + vector192;
						dust8.velocity = Vector2.Zero;
						dust8.noGravity = true;
						dust8.noLight = true;
						dust8.fadeIn = 1.5f;
						dust8.scale = 0.5f;
					}
				}
				break;
			default: return;
		}
		handled = true;
	}

	static partial void ServiceStyle93(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 9300 || id > 9399) return;
		switch (id)
		{
			case 9300:
				for (int num1355 = 0; num1355 < 4; num1355++)
				{
					int num1356 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X + num1355 * 40 - 150, (int)npc.Center.Y, 492, npc.whoAmI, npc.whoAmI, num1355, 0f, 60 * num1355);
					Main.npc[num1356].TargetClosest(faceTarget: false);
					Main.npc[num1356].timeLeft = 600;
					Main.npc[num1356].netUpdate = true;
					npc.ai[num1355] = num1356;
					Kit12RefreshPeer(num1356);
				}
				InvalidateContext();
				break;
			case 9301:
			{
				Vector2 vector191 = new Vector2((Main.rand.NextFloat() - 0.5f) * (float)(npc.width - 70), (Main.rand.NextFloat() - 0.5f) * 20f - (float)(npc.height / 2) - 20f).RotatedBy(npc.rotation);
				vector191 += npc.Center;
				int num1358 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)vector191.X, (int)vector191.Y, Utils.SelectRandom<int>(Main.rand, 213, 215, 214, 212));
				Main.npc[num1358].velocity = new Vector2((Main.rand.NextFloat() - 0.5f) * 5f, -8.01f) + npc.velocity;
				Main.npc[num1358].netUpdate = true;
				Main.npc[num1358].timeLeft = 600;
				InvalidateContext();
				break;
			}
			default: return;
		}
		handled = true;
	}
}
