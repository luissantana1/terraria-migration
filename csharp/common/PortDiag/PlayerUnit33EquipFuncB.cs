namespace Terraria.PortDiag;

// ABI 34 unit 33 `equip_func_b` (plans/58, plans/player-abi34-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u33_equip_func_b.rs. Presentation and service ids 233000..=233999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit33(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit33(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
	}
}
