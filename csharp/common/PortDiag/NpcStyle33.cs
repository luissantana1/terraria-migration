namespace Terraria.PortDiag;

// NPC AI style 33 (Skeletron's hands), the host side of rust/crates/terraria_rs/src/npc/ai_033.rs (ids 3300..3399).
internal static unsafe partial class NpcBridge
{
	private const int Style33PresentationHitEffect = 3300;
	private const int Style33ServiceRefresh = 3300;

	static partial void PresentationStyle33(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style33PresentationHitEffect) return;
		StyleKitHitEffect(npc, ref c);
		handled = true;
	}

	static partial void ServiceStyle33(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style33ServiceRefresh) return;
		StyleKitRefreshPeers(ref c, 1, 1);
		handled = true;
	}
}
