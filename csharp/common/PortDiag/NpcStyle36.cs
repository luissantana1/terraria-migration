namespace Terraria.PortDiag;

// NPC AI style 36 (Prime Laser), the host side of rust/crates/terraria_rs/src/npc/ai_036.rs (ids 3600..=3699).
internal static unsafe partial class NpcBridge
{
	private const int Style36ServiceRefreshPeer = 3600, Style36ServiceHitEffect = 3601;

	static partial void ServiceStyle36(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style36ServiceRefreshPeer:
			{
				// The head ran earlier in this tick: repack its row so the native side reads its current state.
				int i = c.Ints[1];
				if (i < 0 || i >= NpcSlots || Main.npc[i] == null) return;
				PackPeer(Main.npc[i], i, ref PeerRow(i));
				break;
			}
			case Style36ServiceHitEffect:
				npc.HitEffect(c.Ints[1], c.Floats[0]);
				break;
			default:
				return;
		}
		handled = true;
	}
}
