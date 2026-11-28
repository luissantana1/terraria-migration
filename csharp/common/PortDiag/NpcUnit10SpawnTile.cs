namespace Terraria.PortDiag;

// ABI 31 spawn unit 10 `spawn_tile` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u10_spawn_tile.rs. Ids 160000..=160999 (npc_unit_id(10, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it). Stub: no ids yet.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit10(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit10(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
	}
}
