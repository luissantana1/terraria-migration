using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 47 (Golem's fists): the host half of rust/crates/terraria_rs/src/npc/ai_047.rs. Presentation ids
// 4700..4702, service ids 4700..4701 (the style 47 block of npc.rs). Bodies are the pristine AI_047_GolemFist code.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle47(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 4700 || id > 4799) return;
		switch (id)
		{
			case 4700: // charge dust
			{
				Vector2 vector3 = Main.rand.NextVector2Circular(80f, 80f);
				Vector2 vector4 = vector3 * -1f * 0.05f;
				Vector2 vector5 = Main.rand.NextVector2Circular(20f, 20f);
				Dust dust = Dust.NewDustPerfect(npc.Center + vector4 + vector3 + vector5, 228, vector4);
				dust.fadeIn = 1.5f;
				dust.scale = 0.5f;
				if (Main.getGoodWorld) dust.noLight = true;
				dust.noGravity = true;
				break;
			}
			case 4701:
				SoundEngine.PlaySound(SoundID.Item14, npc.position);
				break;
			case 4702: // punch trail
			{
				Vector2 vector7 = npc.velocity * 0.5f;
				Vector2 vector8 = Main.rand.NextVector2Circular(20f, 20f);
				Dust.NewDustPerfect(npc.Center + vector7 + vector8, 306, vector7, 0, Main.OurFavoriteColor).scale = 2f;
				break;
			}
			default: return;
		}
		handled = true;
	}

	static partial void ServiceStyle47(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 4700 || id > 4799) return;
		switch (id)
		{
			case 4700:
			{
				float num = npc.GetMyBalance();
				if (Main.getGoodWorld) num += 3f;
				Player p = Main.player[npc.target];
				if ((!p.ZoneLihzhardTemple && !p.ZoneJungle) || (double)p.Center.Y < Main.worldSurface * 16.0) num *= 2f;
				result.FloatValue = num;
				result.IntValue = NPC.golemBoss;
				Kit12RefreshPeer(NPC.golemBoss);
				break;
			}
			case 4701: // getGoodWorld: snuff torches the fist passes
				for (int j = (int)(npc.position.X / 16f) - 1; (float)j < (npc.position.X + (float)npc.width) / 16f + 1f; j++)
				{
					for (int k = (int)(npc.position.Y / 16f) - 1; (float)k < (npc.position.Y + (float)npc.width) / 16f + 1f; k++)
					{
						Tile tile = Main.tile[j, k];
						if (tile != null && tile.active() && TileID.Sets.Torches[tile.type])
						{
							Main.tile[j, k].active(active: false);
							if (Main.netMode == 2) NetMessage.SendTileSquare(-1, j, k);
						}
					}
				}
				break;
			default: return;
		}
		handled = true;
	}
}
