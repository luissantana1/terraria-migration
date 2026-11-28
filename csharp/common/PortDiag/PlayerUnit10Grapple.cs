namespace Terraria.PortDiag;

// ABI 32 unit 10 `grapple` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u10_grapple.rs. Presentation and service ids 210000..=210999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit10(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit10(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
