using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 22 (hovering casters): the host half of rust/crates/terraria_rs/src/npc/ai_022.rs. Presentation ids
// 2200..2203, service 2200. Bodies are the pristine aiStyle 22 code, `this` as `npc`; the native side has already
// added netOffset to the position where pristine does.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle22(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 2200 || id > 2299) return;
		switch (id)
		{
			case 2200:
				Lighting.AddLight(c.Ints[1], c.Ints[2], c.Floats[0], c.Floats[1], c.Floats[2]);
				break;
			case 2201:
			{
				int num322 = Dust.NewDust(npc.position, npc.width, npc.height, 55, 0f, 0f, 200, npc.color);
				Dust dust = Main.dust[num322];
				dust.velocity *= 0.3f;
				break;
			}
			case 2202:
			{
				int num323 = Dust.NewDust(npc.position, npc.width, npc.height, 92, 0f, 0f, 200);
				Dust dust = Main.dust[num323];
				dust.velocity *= 0.3f;
				Main.dust[num323].noGravity = true;
				break;
			}
			case 2203:
				SoundEngine.PlaySound(SoundID.NPCDeath55, c.Ints[1], c.Ints[2]);
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle22(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != 2200) return;
		result.BoolValue = B(Main.pumpkinMoon);
		handled = true;
	}
}
