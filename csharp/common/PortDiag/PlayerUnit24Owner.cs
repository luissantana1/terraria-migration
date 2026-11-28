namespace Terraria.PortDiag;

// ABI 33 unit 24 `owner` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u24_owner.rs. Presentation and service ids 224000..=224999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit24(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit24(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
