using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 2 (N28-004), the host side of rust/crates/terraria_rs/src/npc/ai_002.rs (ids 200..=299).
internal static unsafe partial class NpcBridge
{
	private const int Style2PresentationLight116 = 200, Style2PresentationEyeDust = 201;
	private const int Style2ServiceDespawnDiscouraged = 200;

	static partial void PresentationStyle2(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style2PresentationLight116:
				Lighting.AddLight(c.Ints[1], c.Ints[2], c.Floats[0], c.Floats[1], c.Floats[2]);
				handled = true;
				return;
			case Style2PresentationEyeDust:
			{
				npc.position += npc.netOffset;
				int num = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + (float)npc.height * 0.25f), npc.width, (int)((float)npc.height * 0.5f), 5, npc.velocity.X, 2f);
				Main.dust[num].velocity.X *= 0.5f;
				Main.dust[num].velocity.Y *= 0.1f;
				npc.position -= npc.netOffset;
				handled = true;
				return;
			}
		}
	}

	static partial void ServiceStyle2(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style2ServiceDespawnDiscouraged) return;
		result.BoolValue = B(NPC.DespawnEncouragement_AIStyle2_FloatingEye_IsDiscouraged(npc.type, npc.position, npc.target));
		handled = true;
	}
}
