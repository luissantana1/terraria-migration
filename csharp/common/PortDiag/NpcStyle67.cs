using System.Reflection;

namespace Terraria.PortDiag;

// NPC AI style 67 (snails), the host side of rust/crates/terraria_rs/src/npc/ai_067.rs (ids 6700..=6799).
internal static unsafe partial class NpcBridge
{
	private const int Style67PresentationLight = 6700;
	private const int Style67ServiceShimmered = 6700;
	private static MethodInfo _style67GetShimmered;

	static partial void PresentationStyle67(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style67PresentationLight) return;
		Lighting.AddLight(c.Ints[1], c.Ints[2], c.Floats[0], c.Floats[1], c.Floats[2]);
		handled = true;
	}

	static partial void ServiceStyle67(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style67ServiceShimmered) return;
		if (_style67GetShimmered == null) _style67GetShimmered = typeof(NPC).GetMethod("GetShimmered", BindingFlags.Instance | BindingFlags.NonPublic);
		_style67GetShimmered.Invoke(npc, null);
		InvalidateContext();
		handled = true;
	}
}
