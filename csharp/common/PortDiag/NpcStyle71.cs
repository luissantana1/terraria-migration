using Terraria.Audio;

namespace Terraria.PortDiag;

// NPC AI style 71 (sharkron): the host half of rust/crates/terraria_rs/src/npc/ai_071.rs. Service 7100.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle71(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle71(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != 7100) return;
		if (npc.DeathSound != null)
		{
			SoundEngine.PlaySound(npc.DeathSound, npc.position);
		}
		npc.life = 0;
		npc.HitEffect();
		npc.active = false;
		handled = true;
	}
}
