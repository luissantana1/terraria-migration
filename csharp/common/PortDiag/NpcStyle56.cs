namespace Terraria.PortDiag;

// NPC AI style 56 (NPC.cs 33026): the host half of rust/crates/terraria_rs/src/npc/ai_056.rs (ids 5600..).
internal static unsafe partial class NpcBridge
{
	private const int Style56PresentationDust = 5600;

	static partial void PresentationStyle56(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style56PresentationDust:
			{
				npc.position += npc.netOffset;
				int num890 = Dust.NewDust(npc.position, npc.width, npc.height, 180);
				Dust dust = Main.dust[num890];
				dust.velocity *= 0.1f;
				Main.dust[num890].scale = 1.3f;
				Main.dust[num890].noGravity = true;
				npc.position -= npc.netOffset;
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle56(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled) { }
}
