using Terraria.Audio;

namespace Terraria.PortDiag;

// NPC AI style 125 (clumsy balloon slime): the host half of rust/crates/terraria_rs/src/npc/ai_125.rs (service ids
// 12500..12501). Bodies are the pristine NPC.AI_125_ClumsySlimeBalloon statements (NPC.cs 44181).
internal static unsafe partial class NpcBridge
{
	private const int Style125SWindTarget = 12500, Style125SPop = 12501;

	static partial void PresentationStyle125(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle125(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style125SWindTarget:
				result.FloatValue = Main.windSpeedTarget;
				break;
			case Style125SPop:
				npc.HitEffect();
				npc.active = false;
				npc.netUpdate = true;
				SoundEngine.PlaySound(npc.DeathSound, npc.position);
				break;
			default:
				return;
		}
		handled = true;
	}
}
