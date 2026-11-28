namespace Terraria.PortDiag;

// ABI 31 spawn unit 12 `select_b` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u12_select_b.rs. Ids 162000..=162999 (npc_unit_id(12, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it).
//
// Ids:
//   162000 service: bool_value = SpecialSeedFeatures.NoDungeonGuardian (Main.onlyShimmerOceanWorlds).
internal static unsafe partial class NpcBridge
{
	private const int Unit12NoDungeonGuardian = 162000;

	static partial void PresentationUnit12(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit12(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit12NoDungeonGuardian:
				result.BoolValue = (byte)(Terraria.GameContent.SpecialSeedFeatures.NoDungeonGuardian ? 1 : 0);
				handled = true;
				break;
		}
	}
}
