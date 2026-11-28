namespace Terraria.PortDiag;

// ABI 30 update unit 2 `buffs` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u2_buffs.rs. Ids 152000..=152999 (npc_unit_id(2, n)) only.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit2(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		// Unit 2 presentation ids go here (switch on c.Ints[0], set handled = true).
	}

	static partial void ServiceUnit2(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		// Unit 2 service ids go here (switch on c.Ints[0], write result.IntValue / FloatValue / BoolValue, set handled = true).
	}
}
