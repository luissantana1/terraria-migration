namespace Terraria.PortDiag;

// ABI 32 unit 8 `dash` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u8_dash.rs. Presentation and service ids 208000..=208999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit8(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit8(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
