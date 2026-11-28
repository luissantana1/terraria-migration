using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 40 (wall spiders): the host half of rust/crates/terraria_rs/src/npc/ai_040.rs. Service ids 4000..4001
// (the style 40 block of npc.rs).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle40(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle40(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 4000 || id > 4099) return;
		switch (id)
		{
			case 4000:
				result.IntValue = Kit12ProjectileDamage(npc, c.Floats[0], c.Floats[1]);
				break;
			case 4001:
			{
				int into = c.Ints[1];
				bool ok = !npc.NPCCanStickToWalls(into) && npc.TryMoveToTransformableSpaceInto(into);
				if (ok)
				{
					npc.Transform(into, 0f, 0f, 0f, 0f, withReposition: false);
					InvalidateContext();
				}
				result.BoolValue = B(ok);
				break;
			}
			default: return;
		}
		handled = true;
	}
}
