namespace Terraria.PortDiag;

// ABI 32 unit 1 `body_a` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u1_body_a.rs. Presentation and service ids 201000..=201999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit1(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit1(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
