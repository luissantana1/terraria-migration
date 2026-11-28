namespace Terraria.PortDiag;

// NPC AI style 66 (walking critters): the host half of rust/crates/terraria_rs/src/npc/ai_066.rs (ids 6600..6699).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle66(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != 6600) return;
		float num1047 = c.Floats[0];
		num1047 *= (Main.essScale + 0.5f) / 2f;
		Lighting.AddLight(c.Ints[1], c.Ints[2], 0.3f * num1047, 0.1f * num1047, 0.25f * num1047);
		handled = true;
	}

	static partial void ServiceStyle66(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != 6600) return;
		npc.position += new Microsoft.Xna.Framework.Vector2(0f, 16f);
		npc.Transform(375);
		InvalidateContext();
		handled = true;
	}
}
