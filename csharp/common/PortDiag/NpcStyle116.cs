using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 116 (water striders): the host half of rust/crates/terraria_rs/src/npc/ai_116.rs. Service 11600.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle116(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle116(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != 11600) return;
		result.BoolValue = B(Collision.GetWaterLine(new Point(c.Ints[1], c.Ints[2]), out float waterLineHeight));
		result.FloatValue = waterLineHeight;
		handled = true;
	}
}
