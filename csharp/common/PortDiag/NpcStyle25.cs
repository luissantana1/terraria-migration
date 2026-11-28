namespace Terraria.PortDiag;

// NPC AI style 25 (mimics): the host side of rust/crates/terraria_rs/src/npc/ai_025.rs (ids 2500..=2599).
internal static unsafe partial class NpcBridge
{
	private const int Style25ServiceSnowMoon = 2500;

	static partial void ServiceStyle25(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style25ServiceSnowMoon) return;
		result.BoolValue = B(Main.snowMoon);
		handled = true;
	}
}
