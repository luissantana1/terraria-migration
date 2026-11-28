using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 27 (the Wall of Flesh), the host side of rust/crates/terraria_rs/src/npc/ai_027.rs (ids 2700..2799).
internal static unsafe partial class NpcBridge
{
	static partial void ServiceStyle27(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 2700:
				npc.NetUpdateLowPriority();
				if (c.Ints[1] != 0)
				{
					Main.wofDrawAreaBottom = -1;
					Main.wofDrawAreaTop = -1;
				}
				result.IntValue = Main.wofDrawAreaBottom;
				result.FloatValue = Main.wofDrawAreaTop;
				handled = true;
				return;
			case 2701:
			{
				int i = c.Ints[1];
				if (i < 0 || i > Main.maxNPCs || Main.npc[i] == null) return;
				Main.npc[i].velocity = new Vector2(c.Floats[0], Main.npc[i].velocity.Y);
				handled = true;
				return;
			}
			case 2702:
				Main.wofDrawAreaTop = c.Ints[1];
				Main.wofDrawAreaBottom = c.Ints[2];
				Main.wofNPCIndex = c.Ints[3];
				handled = true;
				return;
		}
	}
}
