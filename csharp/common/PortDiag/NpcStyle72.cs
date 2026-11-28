namespace Terraria.PortDiag;

// NPC AI style 72 (the saucer turret's shield), the host side of rust/crates/terraria_rs/src/npc/ai_072.rs (ids 7200..7299).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle72(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != 7200) return;
		Lighting.AddLight(c.Ints[1], c.Ints[2], 0.1f, 0.5f, 0.7f);
		handled = true;
	}

	static partial void ServiceStyle72(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 7200: // repack the parent's peer row, answer its gfxOffY
			{
				int i = c.Ints[1];
				if (i < 0 || i > Main.maxNPCs || Main.npc[i] == null) return;
				if (i < NpcSlots) PackPeer(Main.npc[i], i, ref PeerRow(i));
				result.FloatValue = Main.npc[i].gfxOffY;
				handled = true;
				return;
			}
			case 7201:
				npc.HitEffect();
				handled = true;
				return;
		}
	}
}
