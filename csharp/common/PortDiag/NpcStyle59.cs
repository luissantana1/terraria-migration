namespace Terraria.PortDiag;

// NPC AI style 59 (Pumpking scythe hands): the host half of rust/crates/terraria_rs/src/npc/ai_059.rs (service ids
// 5900..5901). Bodies are the pristine NPC.AI() statements (NPC.cs 33516).
internal static unsafe partial class NpcBridge
{
	private const int Style59SRefreshPeer = 5900, Style59SDie = 5901;

	static partial void PresentationStyle59(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle59(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style59SRefreshPeer:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= NpcSlots || Main.npc[i] == null) return;
				PackPeer(Main.npc[i], i, ref PeerRow(i));
				break;
			}
			case Style59SDie:
				npc.HitEffect();
				npc.checkDead();
				npc.active = false;
				if (Main.netMode == 2) NetMessage.SendData(28, -1, -1, null, npc.whoAmI, -1f);
				InvalidateContext();
				break;
			default:
				return;
		}
		handled = true;
	}
}
