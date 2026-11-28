namespace Terraria.PortDiag;

// NPC AI style 35 (Skeletron Prime's cannon), the host side of rust/crates/terraria_rs/src/npc/ai_035.rs (ids
// 3500..3599).
internal static unsafe partial class NpcBridge
{
	private const int Style35PresentationHitEffect = 3500;
	private const int Style35ServiceRefresh = 3500;

	static partial void PresentationStyle35(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style35PresentationHitEffect) return;
		StyleKitHitEffect(npc, ref c);
		handled = true;
	}

	static partial void ServiceStyle35(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style35ServiceRefresh) return;
		StyleKitRefreshPeers(ref c, 1, 1);
		handled = true;
	}
}
