namespace Terraria.PortDiag;

// ABI 35 unit 38 `dodge_dead_ghost` (plans/58, plans/player-abi35-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u38_dodge_dead_ghost.rs. Presentation and service ids 238000..=238999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit38(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit38(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
