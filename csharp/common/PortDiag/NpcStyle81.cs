using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 81 (True Eyes of Cthulhu): the host half of rust/crates/terraria_rs/src/npc/ai_081.rs. Presentation ids
// 8100..8102, service ids 8100..8102 (the style 81 block of npc.rs). Bodies are the pristine AI_081_TrueEyeOfCthulhu code.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle81(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 8100 || id > 8199) return;
		switch (id)
		{
			case 8100: npc.HitEffect(); break;
			case 8101: Kit12EyeChargeDust(npc, c.Ints[1], new Vector2(30f)); break;
			case 8102:
			{
				Vector2 vector5 = new Vector2(c.Floats[0], c.Floats[1]);
				for (int k = 0; k < 2; k++)
				{
					int num14 = Dust.NewDust(npc.Center + vector5 - Vector2.One * 4f, 0, 0, 229);
					Main.dust[num14].velocity += vector5 / 15f;
					Main.dust[num14].noGravity = true;
				}
				break;
			}
			default: return;
		}
		handled = true;
	}

	static partial void ServiceStyle81(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 8100 || id > 8199) return;
		switch (id)
		{
			case 8100: Kit12RefreshPeer(c.Ints[1]); break;
			case 8101:
			{
				Vector2 push = new Vector2(c.Floats[0], c.Floats[1]);
				for (int l = 0; l < 1000; l++)
				{
					Projectile projectile = Main.projectile[l];
					if (projectile.active && projectile.type == 454 && projectile.ai[1] == (float)npc.whoAmI && projectile.ai[0] != -1f)
					{
						projectile.velocity += push;
						projectile.netUpdate = true;
					}
				}
				break;
			}
			case 8102:
			{
				Vector2 vector6 = new Vector2(c.Floats[0], c.Floats[1]);
				for (int m = 0; m < 1000; m++)
				{
					Projectile projectile2 = Main.projectile[m];
					if (projectile2.active && projectile2.type == 454 && projectile2.ai[1] == (float)npc.whoAmI && projectile2.ai[0] != -1f)
					{
						projectile2.ai[0] = -1f;
						projectile2.velocity = vector6;
						projectile2.netUpdate = true;
					}
				}
				break;
			}
			default: return;
		}
		handled = true;
	}
}
