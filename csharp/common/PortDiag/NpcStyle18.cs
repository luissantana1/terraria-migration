namespace Terraria.PortDiag;

// NPC AI style 18 (jellyfish, sharks): the host side of rust/crates/terraria_rs/src/npc/ai_018.rs (ids 1800..=1899).
internal static unsafe partial class NpcBridge
{
	private const int Style18PresentationLight = 1800;
	private const int Style18ServicePlayerWet = 1800;

	static partial void PresentationStyle18(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style18PresentationLight) return;
		Lighting.AddLight(c.Ints[1], c.Ints[2], c.Floats[0], c.Floats[1], c.Floats[2]);
		handled = true;
	}

	static partial void ServiceStyle18(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style18ServicePlayerWet) return;
		int i = c.Ints[1];
		if (i < 0 || i >= Main.player.Length) return;
		Player player = Main.player[i];
		result.BoolValue = B(player != null && player.wet && !player.dead);
		handled = true;
	}
}
