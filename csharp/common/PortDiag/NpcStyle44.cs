namespace Terraria.PortDiag;

// NPC AI style 44 (fliers, blood squid 587), the host side of rust/crates/terraria_rs/src/npc/ai_044.rs (ids 4400..4499).
// The dust loops run with npc.position already shifted by netOffset (the native side shifts and unshifts it).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle44(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 4400:
				for (int num706 = 0; num706 < 15; num706++)
				{
					Dust dust4 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 5);
					dust4.velocity *= 0.5f;
					dust4.scale = 1f + Main.rand.NextFloat() * 0.5f;
					dust4.fadeIn = 1.5f + Main.rand.NextFloat() * 0.5f;
					dust4.velocity += npc.velocity * 0.5f;
				}
				handled = true;
				return;
			case 4401:
				for (int num707 = 0; num707 < 2; num707++)
				{
					Dust dust5 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 5);
					dust5.velocity *= 1f;
					dust5.scale = 1f + Main.rand.NextFloat() * 0.5f;
					dust5.fadeIn = 1.5f + Main.rand.NextFloat() * 0.5f;
					dust5.velocity += npc.velocity * 0.3f;
				}
				handled = true;
				return;
			case 4402:
			{
				Dust dust6 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 5);
				dust6.velocity *= 0f;
				dust6.alpha = 120;
				dust6.scale = 0.7f + Main.rand.NextFloat() * 0.5f;
				dust6.velocity += npc.velocity * 0.3f;
				handled = true;
				return;
			}
		}
	}

	static partial void ServiceStyle44(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != 4400) return;
		int i = c.Ints[1];
		if (i < 0 || i >= Main.player.Length || Main.player[i] == null) return;
		result.BoolValue = B(Main.player[i].wet);
		handled = true;
	}
}
