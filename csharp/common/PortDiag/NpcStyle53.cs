namespace Terraria.PortDiag;

// NPC AI style 53 (Plantera's tentacles), the host side of rust/crates/terraria_rs/src/npc/ai_053.rs (ids 5300..5399).
internal static unsafe partial class NpcBridge
{
	static partial void ServiceStyle53(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != 5300) return;
		result.IntValue = NPC.plantBoss;
		Style55RefreshPeer(NPC.plantBoss);
		Style55RefreshPeer(c.Ints[1]);
		handled = true;
	}
}
