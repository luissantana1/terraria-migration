using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 61 (Everscream, NPC.cs 34013): the host half of rust/crates/terraria_rs/src/npc/ai_061.rs (ids 6100..).
internal static unsafe partial class NpcBridge
{
	private const int Style61PresentationLight = 6100;

	static partial void PresentationStyle61(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style61PresentationLight:
			{
				Vector2 center16 = npc.Center;
				Point point3 = center16.ToTileCoordinates();
				if (WorldGen.InWorld(point3.X, point3.Y) && !WorldGen.SolidTile(point3.X, point3.Y))
				{
					Lighting.AddLight(center16, 0.3f, 0.26f, 0.05f);
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle61(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled) { }
}
