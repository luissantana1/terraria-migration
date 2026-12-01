namespace Terraria.PortDiag;

// ABI 35 unit 37 `hurt` (plans/58, plans/player-abi35-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u37_hurt.rs. Presentation and service ids 237000..=237999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit37(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit37(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
