namespace Terraria.PortDiag;

// NPC AI style 46 (Golem's head, NPC.cs 31384): the host half of rust/crates/terraria_rs/src/npc/ai_046.rs (ids
// 4600..). Bodies are the pristine statements, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	private const int Style46ServiceStart = 4600, Style46ServiceLaser = 4601;

	static partial void PresentationStyle46(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle46(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style46ServiceStart:
			{
				result.FloatValue = Style45Balance(npc, 3f);
				int golem = NPC.golemBoss;
				result.IntValue = golem;
				// The native side reads the body's center from the peer table: refresh its row (the body may have moved this tick).
				if (golem >= 0 && golem < NpcSlots && Main.npc[golem] != null) PackPeer(Main.npc[golem], golem, ref PeerRow(golem));
				break;
			}
			case Style46ServiceLaser:
			{
				int num749 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], 259, 28, 0f, Main.myPlayer);
				Main.projectile[num749].timeLeft = 300;
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
