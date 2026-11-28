namespace Terraria.PortDiag;

// ABI 30 update unit 6 `strike` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u6_strike.rs. Ids 156000..=156999 (npc_unit_id(6, n)) only.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit6(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		// Unit 6 presentation ids go here (switch on c.Ints[0], set handled = true).
	}

	static partial void ServiceUnit6(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		// Unit 6 service ids go here (switch on c.Ints[0], write result.IntValue / FloatValue / BoolValue, set handled = true).
	}
}
