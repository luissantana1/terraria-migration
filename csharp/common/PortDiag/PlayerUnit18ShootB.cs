namespace Terraria.PortDiag;

// ABI 33 unit 18 `shoot_b` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u18_shoot_b.rs. Presentation and service ids 218000..=218999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit18(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit18(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
