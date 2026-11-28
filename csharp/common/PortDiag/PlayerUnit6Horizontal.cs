namespace Terraria.PortDiag;

// ABI 32 unit 6 `horizontal` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u6_horizontal.rs. Presentation and service ids 206000..=206999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit6(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit6(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
