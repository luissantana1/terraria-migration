namespace Terraria.PortDiag;

// ABI 34 unit 26 `buffs_b` (plans/58, plans/player-abi34-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u26_buffs_b.rs. Presentation and service ids 226000..=226999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit26(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit26(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
