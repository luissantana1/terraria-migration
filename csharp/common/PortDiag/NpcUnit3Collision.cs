namespace Terraria.PortDiag;

// ABI 30 update unit 3 `collision` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u3_collision.rs. Ids 153000..=153999 (npc_unit_id(3, n)) only.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationUnit3(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		// Unit 3 presentation ids go here (switch on c.Ints[0], set handled = true).
	}

	static partial void ServiceUnit3(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		// Unit 3 service ids go here (switch on c.Ints[0], write result.IntValue / FloatValue / BoolValue, set handled = true).
	}
}
