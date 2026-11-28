namespace Terraria.PortDiag;

// ABI 33 unit 23 `tools` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u23_tools.rs. Presentation and service ids 223000..=223999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit23(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit23(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
