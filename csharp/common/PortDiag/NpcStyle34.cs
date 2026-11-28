namespace Terraria.PortDiag;

// NPC AI style 34 (Skeletron Prime's vice): the host side of rust/crates/terraria_rs/src/npc/ai_034.rs (ids 3400..=3499).
internal static unsafe partial class NpcBridge
{
	private const int Style34ServiceRefreshPeer = 3400, Style34ServiceHitEffect = 3401;

	static partial void ServiceStyle34(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style34ServiceRefreshPeer:
			{
				// Pristine reads Main.npc[(int)ai[1]] (201 entries); the peer table holds 0..199, so 200 stays unpacked
				// and the native side refuses it (managed fallback).
				int i = c.Ints[1];
				if (i < 0 || i >= Main.npc.Length) return;
				if (i < NpcSlots && Main.npc[i] != null) PackPeer(Main.npc[i], i, ref PeerRow(i));
				break;
			}
			case Style34ServiceHitEffect:
				npc.HitEffect();
				break;
			default:
				return;
		}
		handled = true;
	}
}
