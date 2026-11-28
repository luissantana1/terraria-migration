using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 14 (bats and erratic fliers): the host half of rust/crates/terraria_rs/src/npc/ai_014.rs. Service ids
// 1400..1402 (the style 14 block of npc.rs).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle14(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle14(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 1400 || id > 1499) return;
		switch (id)
		{
			case 1400: // Transform(i1)
				npc.Transform(c.Ints[1]);
				InvalidateContext();
				break;
			case 1401: // Main.player[i1].wet
			{
				int p = c.Ints[1];
				result.BoolValue = B(p >= 0 && p < Main.player.Length && Main.player[p] != null && Main.player[p].wet);
				break;
			}
			case 1402: // a shot: spawn, then timeLeft = 300
			{
				int num = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], c.Ints[1], c.Ints[2], 0f, Main.myPlayer);
				Main.projectile[num].timeLeft = 300;
				result.IntValue = num;
				break;
			}
			default: return;
		}
		handled = true;
	}
}
