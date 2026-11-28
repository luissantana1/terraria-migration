namespace Terraria.PortDiag;

// NPC AI style 115 (ladybugs), the host side of rust/crates/terraria_rs/src/npc/ai_115.rs (ids 11500..11599).
internal static unsafe partial class NpcBridge
{
	static partial void ServiceStyle115(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != 11500) return;
		result.FloatValue = Main.windSpeedTarget;
		handled = true;
	}
}
