using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 88 (Mothron): the host half of rust/crates/terraria_rs/src/npc/ai_088.rs. Service ids 8800..8802 (the
// style 88 block of npc.rs); no presentation ids. Bodies are the pristine NPC.AI code for that spot.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle88(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle88(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 8800 || id > 8899) return;
		switch (id)
		{
			case 8800: result.FloatValue = npc.GetKnockbackMultiplier_ScaledByDifficulty(c.Floats[0]); break;
			case 8801: Style88SpotSearch(npc, c.Ints[1] != 0); break;
			case 8802:
			{
				int n = c.Ints[1];
				if (n < 0 || n >= Main.npc.Length || Main.npc[n] == null) return;
				Main.npc[n].netUpdate = true;
				break;
			}
			default: return;
		}
		handled = true;
	}

	// The `ai[0] == 4f` search loop of pristine aiStyle 88 (ai[0..2] already zeroed by the native side).
	private static void Style88SpotSearch(NPC npc, bool flag98)
	{
		Player player = Main.player[npc.target];
		for (int num1314 = 0; num1314 < 1000; num1314++)
		{
			int num1315 = (int)player.Center.X / 16;
			int num1316 = (int)player.Center.Y / 16;
			int num1317 = 30 + num1314 / 50;
			int num1318 = 20 + num1314 / 75;
			num1315 += Main.rand.Next(-num1317, num1317 + 1);
			num1316 += Main.rand.Next(-num1318, num1318 + 1);
			if (WorldGen.SolidTile(num1315, num1316))
			{
				continue;
			}
			bool flag99 = false;
			int num1319 = 50;
			while (num1319 > 0)
			{
				num1319--;
				if (!WorldGen.InWorld(num1315, num1316, 5))
				{
					flag99 = true;
					break;
				}
				Tile tile2 = Main.tile[num1315, num1316];
				if (tile2 == null)
				{
					flag99 = true;
					break;
				}
				if (tile2.liquid > 0 && tile2.lava())
				{
					flag99 = true;
					break;
				}
				Tile tile3 = Main.tile[num1315, num1316 - 1];
				if (tile3 == null)
				{
					flag99 = true;
					break;
				}
				if (tile3.liquid > 0 && tile3.lava())
				{
					flag99 = true;
					break;
				}
				if (WorldGen.SolidTile(num1315, num1316) || (flag98 && (double)num1316 > Main.worldSurface))
				{
					break;
				}
				num1316++;
			}
			if (!((num1319 <= 0) | flag99) && (new Vector2(num1315 * 16 + 8, num1316 * 16 + 8) - player.Center).Length() < 600f)
			{
				npc.ai[0] = 4.1f;
				npc.ai[1] = num1315;
				npc.ai[2] = num1316;
				break;
			}
		}
	}
}
