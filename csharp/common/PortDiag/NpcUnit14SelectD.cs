namespace Terraria.PortDiag;

// ABI 31 spawn unit 14 `select_d` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u14_select_d.rs. Ids 164000..=164999 (npc_unit_id(14, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it). Stub: no ids yet.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit14(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit14(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
	}
}
