namespace Terraria.PortDiag;

// ABI 31 spawn unit 13 `select_c` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u13_select_c.rs. Ids 163000..=163999 (npc_unit_id(13, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it). Stub: no ids yet.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit13(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit13(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
	}
}
