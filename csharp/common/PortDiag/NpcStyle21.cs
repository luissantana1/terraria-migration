namespace Terraria.PortDiag;

// NPC AI style 21 (blazing wheel), the host side of rust/crates/terraria_rs/src/npc/ai_021.rs (ids 2100..2199).
internal static unsafe partial class NpcBridge
{
	private const int Style21PresentationLight = 2100;

	static partial void PresentationStyle21(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style21PresentationLight) return;
		float num308 = (float)(270 - Main.mouseTextColor) / 400f;
		Lighting.AddLight(c.Ints[1], c.Ints[2], 0.9f, 0.3f + num308, 0.2f);
		handled = true;
	}
}
