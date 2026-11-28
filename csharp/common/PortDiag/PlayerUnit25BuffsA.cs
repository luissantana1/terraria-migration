namespace Terraria.PortDiag;

// ABI 34 unit 25 `buffs_a` (plans/58, plans/player-abi34-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u25_buffs_a.rs. Presentation and service ids 225000..=225999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit25(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit25(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
