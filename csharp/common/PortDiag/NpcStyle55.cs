namespace Terraria.PortDiag;

// NPC AI style 55 (the Creeper), the host side of rust/crates/terraria_rs/src/npc/ai_055.rs (ids 5500..5599).
internal static unsafe partial class NpcBridge
{
	/// Repack Main.npc[i]'s peer row when i is a table index, so the native side reads it fresh.
	private static void Style55RefreshPeer(int i)
	{
		if (i >= 0 && i < NpcSlots && Main.npc[i] != null) PackPeer(Main.npc[i], i, ref PeerRow(i));
	}

	static partial void ServiceStyle55(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != 5500) return;
		result.IntValue = NPC.crimsonBoss;
		Style55RefreshPeer(NPC.crimsonBoss);
		handled = true;
	}
}
