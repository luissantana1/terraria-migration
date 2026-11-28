namespace Terraria.PortDiag;

// NPC AI style 42 (lost girl), the host side of rust/crates/terraria_rs/src/npc/ai_042.rs (ids 4200..4299).
internal static unsafe partial class NpcBridge
{
	private const int Style42ServiceTransform = 4200;

	static partial void ServiceStyle42(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style42ServiceTransform) return;
		npc.Transform(c.Ints[1]);
		InvalidateContext();
		handled = true;
	}
}
