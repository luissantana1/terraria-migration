namespace Terraria.PortDiag;

// ABI 33 unit 15 `styles` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u15_styles.rs. Presentation and service ids 215000..=215999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit15(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit15(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
