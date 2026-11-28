namespace Terraria.PortDiag;

// ABI 30 update unit 7 `death` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u7_death.rs. Ids 157000..=157999 (npc_unit_id(7, n)) only.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit7(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		// Unit 7 presentation ids go here (switch on c.Ints[0], set handled = true).
	}

	static partial void ServiceUnit7(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		// Unit 7 service ids go here (switch on c.Ints[0], write result.IntValue / FloatValue / BoolValue, set handled = true).
	}
}
