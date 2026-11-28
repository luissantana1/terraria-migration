namespace Terraria.PortDiag;

// ABI 32 unit 2 `body_b` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u2_body_b.rs. Presentation and service ids 202000..=202999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit2(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit2(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
