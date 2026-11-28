using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 57 (Everscream, Santa-NK1), the host side of rust/crates/terraria_rs/src/npc/ai_057.rs (ids 5700..5799).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle57(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 5700:
				if (c.Ints[1] == 344) Lighting.AddLight(npc.Bottom + new Vector2(0f, -30f), 0.3f, 0.16f, 0.125f);
				else Lighting.AddLight(npc.Bottom + new Vector2(0f, -30f), 0.3f, 0.125f, 0.06f);
				handled = true;
				return;
			case 5701:
			{
				int num892 = Dust.NewDust(npc.position + Main.rand.NextVector2Square(0f, 1f) * npc.Size - new Vector2(1f, 2f), 10, 14, 245, 0f, 0f, 254, Color.Transparent, 0.25f);
				Dust dust = Main.dust[num892];
				dust.velocity *= 0.2f;
				handled = true;
				return;
			}
		}
	}
}
