using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 80 (Martian Probe, NPC.cs 36920): the host half of rust/crates/terraria_rs/src/npc/ai_080.rs (ids 8000..).
internal static unsafe partial class NpcBridge
{
	private const int Style80PresentationLight = 8000;
	private const int Style80ServiceInvasion = 8000;

	static partial void PresentationStyle80(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style80PresentationLight:
			{
				Vector3 rgb = Color.SkyBlue.ToVector3();
				if (c.Ints[1] != 0)
				{
					rgb = Color.Red.ToVector3();
				}
				rgb *= 0.65f;
				Lighting.AddLight(npc.Center, rgb);
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle80(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style80ServiceInvasion:
				Main.StartInvasion(4);
				break;
			default:
				return;
		}
		handled = true;
	}
}
