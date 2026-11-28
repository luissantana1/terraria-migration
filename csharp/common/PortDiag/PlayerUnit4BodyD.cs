namespace Terraria.PortDiag;

// ABI 32 unit 4 `body_d` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u4_body_d.rs. Presentation and service ids 204000..=204999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit4(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit4(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
