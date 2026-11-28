namespace Terraria.PortDiag;

// NPC AI style 23 (flying weapons), the host side of rust/crates/terraria_rs/src/npc/ai_023.rs (ids 2300..=2399).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle23(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != 2300) return;
		int x = (int)((npc.position.X + (float)(npc.width / 2)) / 16f);
		int y = (int)((npc.position.Y + (float)(npc.height / 2)) / 16f);
		if (npc.type == 83) Lighting.AddLight(x, y, 0.2f, 0.05f, 0.3f);
		else if (npc.type == 179) Lighting.AddLight(x, y, 0.3f, 0.15f, 0.05f);
		else Lighting.AddLight(x, y, 0.05f, 0.2f, 0.3f);
		handled = true;
	}
}
