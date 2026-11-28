namespace Terraria.PortDiag;

// ABI 31 spawn unit 9 `spawn_flow` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u9_spawn_flow.rs. Ids 159000..=159999 (npc_unit_id(9, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it). Stub: no ids yet.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit9(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit9(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
	}
}
