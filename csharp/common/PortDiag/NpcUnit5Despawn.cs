namespace Terraria.PortDiag;

// ABI 30 update unit 5 `despawn` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u5_despawn.rs. Ids 155000..=155999 (npc_unit_id(5, n)) only.
internal static unsafe partial class NpcBridge
{
	private const int Unit5PresentationTrailLight = 155000;

	static partial void PresentationUnit5(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit5PresentationTrailLight:
				// UpdateNPC_UpdateTrails mode 4 (pristine NPC.cs 92131): one AddLight per shifted oldPos slot.
				for (int k = 0; k < c.Ints[1]; k++) Lighting.AddLight(c.Ints[2], c.Ints[3], 0.3f, 0f, 0.2f);
				handled = true;
				break;
		}
	}

	static partial void ServiceUnit5(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		// Unit 5 service ids go here (switch on c.Ints[0], write result.IntValue / FloatValue / BoolValue, set handled = true).
	}
}
