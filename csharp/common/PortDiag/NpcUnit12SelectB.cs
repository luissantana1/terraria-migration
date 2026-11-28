namespace Terraria.PortDiag;

// ABI 31 spawn unit 12 `select_b` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u12_select_b.rs. Ids 162000..=162999 (npc_unit_id(12, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it). Stub: no ids yet.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit12(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit12(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
	}
}
