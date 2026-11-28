using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 85 (star cell, brain suckler), the host side of rust/crates/terraria_rs/src/npc/ai_085.rs (service id
// 8500). The body is the pristine `ai[0] == 5f` branch of the aiStyle == 85 block of NPC.AI() (NPC.cs 37324).
internal static unsafe partial class NpcBridge
{
	private const int Style85ServiceLatched = 8500;

	static partial void PresentationStyle85(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle85(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style85ServiceLatched) return;
		Player player22 = Main.player[npc.target];
		if (!player22.active || player22.dead)
		{
			npc.ai[0] = 0f;
			npc.ai[1] = 0f;
			npc.netUpdate = true;
		}
		else
		{
			npc.Center = ((player22.gravDir == 1f) ? player22.Top : player22.Bottom) + new Vector2(player22.direction * 4, 0f);
			npc.gfxOffY = player22.gfxOffY;
			npc.velocity = Vector2.Zero;
			if (!player22.creativeGodMode)
			{
				player22.AddBuff(163, 59);
			}
			InvalidateContext();
		}
		handled = true;
	}
}
