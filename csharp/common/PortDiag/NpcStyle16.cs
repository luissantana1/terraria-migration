namespace Terraria.PortDiag;

// NPC AI style 16 (swimmers), the host side of rust/crates/terraria_rs/src/npc/ai_016.rs (ids 1600..1699).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle16(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != 1600) return;
		Lighting.AddLight(c.Ints[1], c.Ints[2], 0.07f, 0.04f, 0.025f);
		handled = true;
	}

	static partial void ServiceStyle16(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 1600: // Main.player[i1].wet
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.player.Length || Main.player[i] == null) return;
				result.BoolValue = B(Main.player[i].wet);
				handled = true;
				return;
			}
			case 1601:
				npc.NetUpdateIgnoreSpamLimit();
				handled = true;
				return;
		}
	}
}
