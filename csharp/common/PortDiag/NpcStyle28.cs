namespace Terraria.PortDiag;

// NPC AI style 28 (Wall of Flesh eye): the host half of rust/crates/terraria_rs/src/npc/ai_028.rs. Services
// 2800..2801. Style 29 (NpcStyle29.cs) uses the same two answers through Style28WofService.
internal static unsafe partial class NpcBridge
{
	// 0: int = Main.wofNPCIndex, and that NPC's context row is repacked (the wall usually moved earlier this tick and
	// its row may be from the start of the tick). 1: int = Main.wofDrawAreaTop, float = Main.wofDrawAreaBottom.
	private static void Style28WofService(int which, ref NativeNpcHostResult result)
	{
		if (which == 0)
		{
			int index = Main.wofNPCIndex;
			result.IntValue = index;
			if (index >= 0 && index < NpcSlots) PackPeer(Main.npc[index], index, ref PeerRow(index));
		}
		else
		{
			result.IntValue = Main.wofDrawAreaTop;
			result.FloatValue = Main.wofDrawAreaBottom;
		}
	}

	static partial void PresentationStyle28(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle28(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id != 2800 && id != 2801) return;
		Style28WofService(id - 2800, ref result);
		handled = true;
	}
}
