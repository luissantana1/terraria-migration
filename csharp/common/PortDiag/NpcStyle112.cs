using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.GameContent.Achievements;

namespace Terraria.PortDiag;

// NPC AI style 112 (fairy critters): the host half of rust/crates/terraria_rs/src/npc/ai_112.rs. Presentation id 11200,
// service ids 11200..11201 (the style 112 block of npc.rs). Bodies are the pristine AI_112_FairyCritter code.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle112(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 11200 || id > 11299) return;
		switch (id)
		{
			case 11200:
			{
				Color value3 = Color.HotPink;
				Color value4 = Color.LightPink;
				int num17 = 4;
				if (npc.type == 584)
				{
					value3 = Color.LimeGreen;
					value4 = Color.LightSeaGreen;
				}
				if (npc.type == 585)
				{
					value3 = Color.RoyalBlue;
					value4 = Color.LightBlue;
				}
				if ((int)Main.timeForVisualEffects % 2 == 0)
				{
					npc.position += npc.netOffset;
					Dust dust = Dust.NewDustDirect(npc.Center - new Vector2(num17) * 0.5f, num17 + 4, num17 + 4, 278, 0f, 0f, 200, Color.Lerp(value3, value4, Main.rand.NextFloat()), 0.65f);
					dust.velocity *= 0f;
					dust.velocity += npc.velocity * 0.3f;
					dust.noGravity = true;
					dust.noLight = true;
					npc.position -= npc.netOffset;
				}
				Lighting.AddLight(npc.Center, value3.ToVector3() * 0.7f);
				if (Main.netMode != 2)
				{
					Player localPlayer = Main.LocalPlayer;
					if (!localPlayer.dead && localPlayer.HitboxForBestiaryNearbyCheck.Intersects(npc.Hitbox)) AchievementsHelper.HandleSpecialEvent(localPlayer, 22);
				}
				break;
			}
			default: return;
		}
		handled = true;
	}

	static partial void ServiceStyle112(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 11200 || id > 11299) return;
		switch (id)
		{
			case 11200:
			{
				object[] args = new object[] { default(Point) };
				bool found = (bool)Kit12Method("GetFairyTreasureCoords").Invoke(npc, args);
				if (found)
				{
					Point treasureCoords = (Point)args[0];
					npc.ai[0] = treasureCoords.X;
					npc.ai[1] = treasureCoords.Y;
					npc.ai[2] = 3f;
					npc.ai[3] = 0f;
					npc.netUpdate = true;
				}
				else if (c.Ints[1] == 0)
				{
					npc.ai[2] = 6f;
					npc.ai[3] = 0f;
					npc.netUpdate = true;
				}
				result.BoolValue = B(found);
				break;
			}
			case 11201:
				npc.active = false;
				if (Main.netMode == 0)
				{
					NPC.FairyEffects(npc.Center, npc.type - 583);
				}
				else if (Main.netMode == 2)
				{
					npc.life = 0;
					NetMessage.SendData(23, -1, -1, null, npc.whoAmI);
					NetMessage.SendData(112, -1, -1, null, 2, (int)npc.Center.X, (int)npc.Center.Y, 0f, npc.type - 583);
				}
				break;
			default: return;
		}
		handled = true;
	}
}
