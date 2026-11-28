using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 10 (cursed skulls), the host side of rust/crates/terraria_rs/src/npc/ai_010.rs (ids 1000..1099).
internal static unsafe partial class NpcBridge
{
	private const int Style10PresentationItem8 = 1000;

	static partial void PresentationStyle10(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style10PresentationItem8) return;
		SoundEngine.PlaySound(SoundID.Item8, npc.position);
		handled = true;
	}
}
