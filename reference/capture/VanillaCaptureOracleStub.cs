// The three hooks the pristine tree calls into the oracle (Main.DoUpdate), as no-ops for the vanilla capture build
// (tools/build-vanilla-capture.sh); the oracle itself needs the bridges of the instrumented tree.
namespace Terraria.PortDiag;

public static class Oracle
{
	public static void Tick() { }
	public static bool IgnorePause() { return false; }
	public static void Input() { }
}
