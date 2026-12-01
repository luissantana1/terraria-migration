namespace Terraria.PortDiag;

// ABI 35 unit 41 `status` (plans/58, plans/player-abi35-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u41_status.rs. Presentation and service ids 241000..=241999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit41(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit41(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
