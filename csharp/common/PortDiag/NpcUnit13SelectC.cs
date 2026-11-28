namespace Terraria.PortDiag;

// ABI 31 spawn unit 13 `select_c` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u13_select_c.rs. Ids 163000..=163999 (npc_unit_id(13, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it).
internal static unsafe partial class NpcBridge
{
	private const int Unit13ServiceAnyHelpfulFairies = 163001, Unit13ServiceTargetClosest = 163002;

	static partial void PresentationUnit13(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit13(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit13ServiceAnyHelpfulFairies:
			{
				// CheckToSpawnUndergroundFairy (pristine NPC.cs 5850).
				bool any = NPC.AnyHelpfulFairies();
				result.BoolValue = (byte)(any ? 1 : 0);
				result.IntValue = any ? 1 : 0;
				handled = true;
				break;
			}
			case Unit13ServiceTargetClosest:
			{
				// `SpawnNPC(..).TargetClosest()` on the fairy (pristine NPC.cs 3630); index 200 is the dummy slot.
				int i = c.Ints[1];
				if (i < 0 || i >= Main.npc.Length || Main.npc[i] == null) return;
				Main.npc[i].TargetClosest();
				InvalidateContext();
				handled = true;
				break;
			}
		}
	}
}
