using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 52 (Plantera's hooks), the host side of rust/crates/terraria_rs/src/npc/ai_052.rs (ids 5200..5299).
internal static unsafe partial class NpcBridge
{
	static partial void ServiceStyle52(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 5200: // NPC.plantBoss, its peer row, its target's ZoneJungle
			{
				int boss = NPC.plantBoss;
				result.IntValue = boss;
				if (boss >= 0 && boss < NpcSlots)
				{
					Style55RefreshPeer(boss);
					int t = Main.npc[boss].target;
					if (t < 0 || t >= Main.player.Length || Main.player[t] == null) return;
					result.BoolValue = B(Main.player[t].ZoneJungle);
				}
				handled = true;
				return;
			}
			case 5201:
				WorldGen.SpawnPlanteraThorns(new Vector2(c.Floats[0], c.Floats[1]));
				handled = true;
				return;
		}
	}
}
