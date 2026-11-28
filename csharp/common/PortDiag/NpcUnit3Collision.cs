namespace Terraria.PortDiag;

// ABI 30 update unit 3 `collision` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u3_collision.rs. Ids 153000..=153999 (npc_unit_id(3, n)) only.
internal static unsafe partial class NpcBridge
{
	private const int Unit3ServiceFishTransform = 153000;
	private const int Unit3ServiceConveyorBelt = 153001;
	private const int Unit3ServiceCollisionUp = 153002;

	static partial void PresentationUnit3(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		// Unit 3 has no presentation ids.
	}

	static partial void ServiceUnit3(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit3ServiceFishTransform:
				// FishTransformationDuringRain (pristine NPC.cs 94207): Transform + UpdateHomeTileState stay managed.
				CallVoid(npc, "FishTransformationDuringRain");
				InvalidateContext();
				handled = true;
				break;
			case Unit3ServiceConveyorBelt:
				// UpdateCollision (pristine NPC.cs 93901).
				Collision.StepConveyorBelt(npc, 1f);
				handled = true;
				break;
			case Unit3ServiceCollisionUp:
				// The static flag a remix-world sandshark reads without running a collision (NPC.cs 93913 / 94110).
				result.BoolValue = B(Collision.up);
				result.IntValue = Collision.up ? 1 : 0;
				handled = true;
				break;
		}
	}
}
