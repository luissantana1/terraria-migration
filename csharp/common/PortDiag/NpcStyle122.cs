using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 122 (pirate ghost): the host half of rust/crates/terraria_rs/src/npc/ai_122.rs. Presentation 12200.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle122(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != 12200) return;
		SoundEngine.PlaySound(SoundID.NPCHit6, npc.position);
		handled = true;
	}

	static partial void ServiceStyle122(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled) { }
}
