namespace Terraria.PortDiag;

// ABI 30 update unit 8 `contact` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u8_contact.rs. Ids 158000..=158999 (npc_unit_id(8, n)) only. The contact entry 128 has no NPC: npc is null there.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit8(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		// Unit 8 presentation ids go here (switch on c.Ints[0], set handled = true).
	}

	static partial void ServiceUnit8(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		// Unit 8 service ids go here (switch on c.Ints[0], write result.IntValue / FloatValue / BoolValue, set handled = true).
	}
}
