namespace Terraria.PortDiag;

// NPC AI style 89 (the mothron egg), the host side of rust/crates/terraria_rs/src/npc/ai_089.rs (ids 8900..8999).
internal static unsafe partial class NpcBridge
{
	static partial void ServiceStyle89(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != 8900) return;
		npc.Transform(c.Ints[1]);
		InvalidateContext();
		handled = true;
	}
}
