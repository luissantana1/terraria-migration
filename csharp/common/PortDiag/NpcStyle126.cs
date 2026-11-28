using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 126 (AI_126_StatueMimic): the host half of rust/crates/terraria_rs/src/npc/ai_126.rs. Presentation ids
// 12600..12602 (sounds) and service ids 12600..12602. Each body is the pristine code for that spot with `this` as
// `npc`; the Main.rand / genRand draws inside them happen here, in the pristine order.
internal static unsafe partial class NpcBridge
{
	private static FieldInfo _style126Gravity;

	static partial void PresentationStyle126(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 12600: SoundEngine.PlaySound(SoundID.StatueMimicScare, npc.Center); break;
			case 12601: SoundEngine.PlaySound(SoundID.StatueMimicJump, npc.Center); break;
			case 12602: SoundEngine.PlaySound(SoundID.StatueMimicLaugh, npc.Center); break;
			default: return;
		}
		handled = true;
	}

	static partial void ServiceStyle126(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 12600:
				result.IntValue = WorldGen.GetRandomStatueStyleForStatueMimics();
				break;
			case 12601:
				Style126Relocate(npc);
				break;
			case 12602:
				if (_style126Gravity == null) _style126Gravity = typeof(NPC).GetField("gravity", BindingFlags.Static | BindingFlags.NonPublic);
				result.FloatValue = (float)_style126Gravity.GetValue(null);
				break;
			default:
				return;
		}
		handled = true;
	}

	// The dormant relocation, from `if (CanAnyPlayerSeeThisTile(...)) return;` to the end of the search loop.
	private static void Style126Relocate(NPC npc)
	{
		int sWidth = NPC.sWidth, sHeight = NPC.sHeight;
		Player player = Main.player[npc.target];
		if (NPC.CanAnyPlayerSeeThisTile((int)npc.Center.X / 16, (int)npc.Bottom.Y / 16))
		{
			return;
		}
		int num = 0;
		int num2 = -1;
		int num3 = -1;
		if (Math.Abs(player.Center.X - npc.Center.X) < (float)(sWidth / 2))
		{
			num2 = (int)((player.Center.X - (float)(sWidth / 2) - (float)num) / 16f);
			num3 = (int)((player.Center.X + (float)(sWidth / 2) + (float)num) / 16f);
		}
		else if (player.Center.X < npc.Center.X)
		{
			num2 = (int)((player.Center.X + (float)(sWidth / 2) + (float)num) / 16f);
			num3 = (int)(npc.Center.X / 16f);
		}
		else
		{
			num2 = (int)(npc.Center.X / 16f);
			num3 = (int)((player.Center.X - (float)(sWidth / 2) - (float)num) / 16f);
		}
		int num4 = -1;
		int num5 = -1;
		if (Math.Abs(player.Center.Y - npc.Center.Y) < (float)(sHeight / 2))
		{
			num4 = (int)((player.Center.Y - (float)(sHeight / 2) - (float)num) / 16f);
			num5 = (int)((player.Center.Y + (float)(sHeight / 2) + (float)num) / 16f);
		}
		else if (player.Center.Y < npc.Center.Y)
		{
			num4 = (int)((player.Center.Y + (float)(sHeight / 2) + (float)num) / 16f);
			num5 = (int)(npc.Center.Y / 16f);
		}
		else
		{
			num4 = (int)(npc.Center.Y / 16f);
			num5 = (int)((player.Center.Y - (float)(sHeight / 2) - (float)num) / 16f);
		}
		for (int num6 = 10; num6 > 0; num6--)
		{
			int num7 = Main.rand.Next(num2, num3);
			int num8 = Main.rand.Next(num4, num5);
			bool flag = false;
			for (int i = 0; i < 10; i++)
			{
				if (WorldGen.SolidTile2(num7, num8) && WorldGen.SolidTile2(num7 + 1, num8))
				{
					if (!NPC.CanAnyPlayerSeeThisTile(num7 + 1, num8))
					{
						flag = true;
					}
					break;
				}
				num8++;
			}
			if (flag && NPC.IsThisAGoodPlaceForAStatueMimic(num7, num8))
			{
				Vector2 vector2 = new Vector2(num7 * 16 + 16 - npc.width / 2, num8 * 16 - npc.height);
				Vector2 vector3 = npc.position - player.position;
				if ((vector2 - player.position).Length() < vector3.Length())
				{
					if (vector2.X < npc.position.X)
					{
						npc.direction = -1;
					}
					else if (vector2.X > npc.position.X)
					{
						npc.direction = 1;
					}
					npc.position = vector2;
					npc.netUpdate = true;
					break;
				}
			}
		}
	}
}
