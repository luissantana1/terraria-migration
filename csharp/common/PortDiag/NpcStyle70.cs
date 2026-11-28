namespace Terraria.PortDiag;

// NPC AI style 70 (spore clouds): the host half of rust/crates/terraria_rs/src/npc/ai_070.rs (service ids 7000..7001).
internal static unsafe partial class NpcBridge
{
	private const int Style70SWind = 7000, Style70SHitEffect = 7001;

	static partial void PresentationStyle70(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle70(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style70SWind:
				result.FloatValue = Main.windSpeedCurrent;
				break;
			case Style70SHitEffect:
				npc.HitEffect();
				break;
			default:
				return;
		}
		handled = true;
	}
}
