namespace Terraria.PortDiag;

// NPC AI style 50 (NPC.cs 31918): the host half of rust/crates/terraria_rs/src/npc/ai_050.rs (ids 5000..).
internal static unsafe partial class NpcBridge
{
	private const int Style50ServicePop = 5000;

	static partial void PresentationStyle50(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle50(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style50ServicePop:
				npc.life = 0;
				npc.HitEffect(0, 100.0);
				npc.checkDead();
				InvalidateContext();
				break;
			default:
				return;
		}
		handled = true;
	}
}
