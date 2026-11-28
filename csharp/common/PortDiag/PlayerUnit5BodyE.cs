namespace Terraria.PortDiag;

// ABI 32 unit 5 `body_e` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u5_body_e.rs. Presentation and service ids 205000..=205999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit5(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit5(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
