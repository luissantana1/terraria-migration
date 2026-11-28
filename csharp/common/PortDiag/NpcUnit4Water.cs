namespace Terraria.PortDiag;

// ABI 30 update unit 4 `water` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u4_water.rs. Ids 154000..=154999 (npc_unit_id(4, n)) only.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit4(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		// Unit 4 presentation ids go here (switch on c.Ints[0], set handled = true).
	}

	static partial void ServiceUnit4(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		// Unit 4 service ids go here (switch on c.Ints[0], write result.IntValue / FloatValue / BoolValue, set handled = true).
	}
}
