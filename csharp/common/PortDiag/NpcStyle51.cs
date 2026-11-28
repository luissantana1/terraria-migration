using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 51 (Plantera): the host half of rust/crates/terraria_rs/src/npc/ai_051.rs. Presentation id 5100 and
// service ids 5100..5106 (the style 51 block of npc.rs). Bodies are the pristine NPC.AI code for that spot.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle51(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 5100 || id > 5199) return;
		switch (id)
		{
			case 5100: // the phase-2 gores
				Gore.NewGore(new Vector2(npc.position.X + (float)Main.rand.Next(npc.width), npc.position.Y + (float)Main.rand.Next(npc.height)), npc.velocity, 378, npc.scale);
				Gore.NewGore(new Vector2(npc.position.X + (float)Main.rand.Next(npc.width), npc.position.Y + (float)Main.rand.Next(npc.height)), npc.velocity, 379, npc.scale);
				Gore.NewGore(new Vector2(npc.position.X + (float)Main.rand.Next(npc.width), npc.position.Y + (float)Main.rand.Next(npc.height)), npc.velocity, 380, npc.scale);
				break;
			default: return;
		}
		handled = true;
	}

	static partial void ServiceStyle51(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 5100 || id > 5199) return;
		switch (id)
		{
			case 5100: // plantBoss = whoAmI; ZoneJungle of the target
			{
				NPC.plantBoss = npc.whoAmI;
				int t = c.Ints[1];
				if (t < 0 || t >= Main.player.Length || Main.player[t] == null) return;
				result.BoolValue = B(Main.player[t].ZoneJungle);
				break;
			}
			case 5101: // hook centroid sum (first three active aiStyle 52 NPCs)
			{
				float sum = 0f;
				int count = 0;
				for (int i = 0; i < Main.maxNPCs; i++)
				{
					if (Main.npc[i].active && Main.npc[i].aiStyle == 52)
					{
						sum += c.Ints[1] == 0 ? Main.npc[i].Center.X : Main.npc[i].Center.Y;
						count++;
						if (count > 2) break;
					}
				}
				result.IntValue = count;
				result.FloatValue = sum;
				break;
			}
			case 5102: result.IntValue = npc.GetAttackDamage_ScaledByDifficulty(c.Floats[0]); break;
			case 5103: result.IntValue = npc.GetAttackDamage_ForProjectiles(c.Floats[0], c.Floats[1]); break;
			case 5104:
			{
				int p = c.Ints[1];
				if (p < 0 || p >= Main.projectile.Length || Main.projectile[p] == null) return;
				Main.projectile[p].timeLeft = c.Ints[2];
				break;
			}
			case 5105:
			{
				int n = c.Ints[1];
				if (n < 0 || n >= Main.npc.Length || Main.npc[n] == null) return;
				Main.npc[n].ai[3] = c.Floats[0];
				InvalidateContext();
				break;
			}
			case 5106:
			{
				int n = c.Ints[1];
				if (n < 0 || n >= Main.npc.Length || Main.npc[n] == null) return;
				Main.npc[n].velocity = new Vector2(c.Floats[0], c.Floats[1]);
				Main.npc[n].netUpdate = true;
				InvalidateContext();
				break;
			}
			default: return;
		}
		handled = true;
	}
}
