namespace Terraria.PortDiag;

// ABI 31 spawn unit 11 `select_a` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u11_select_a.rs. Ids 161000..=161999 (npc_unit_id(11, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it). Stub: no ids yet.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit11(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit11(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
	}
}
