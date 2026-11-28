namespace Terraria.PortDiag;

// ABI 31 spawn unit 9 `spawn_flow` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u9_spawn_flow.rs. Ids 159000..=159999 (npc_unit_id(9, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it).
//
// Services:
//   159000  float_value = the Spawner constructor's `num`: the npcSlots of the active NPCs of types 315, 325, 327,
//           328, 344, 345, 346, summed in slot order in float (pristine NPC.cs 267-284).
internal static unsafe partial class NpcBridge
{
	private const int U9InvasionBossSlots = 159000;

	static partial void PresentationUnit9(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit9(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U9InvasionBossSlots:
			{
				float num = 0f;
				for (int i = 0; i < Main.maxNPCs; i++)
				{
					NPC npc = Main.npc[i];
					if (npc != null && npc.active)
					{
						switch (npc.type)
						{
						case 315:
						case 325:
						case 327:
						case 328:
						case 344:
						case 345:
						case 346:
							num += npc.npcSlots;
							break;
						}
					}
				}
				result.FloatValue = num;
				handled = true;
				break;
			}
		}
	}
}
