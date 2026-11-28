using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 19 (antlion): the host half of rust/crates/terraria_rs/src/npc/ai_019.rs. Presentation ids 1900..1901,
// service id 1900 (the style 19 block of npc.rs).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle19(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 1900 || id > 1999) return;
		switch (id)
		{
			case 1900:
				SoundEngine.PlaySound(SoundID.Item5, npc.position);
				break;
			case 1901: // burrow sand
			{
				npc.position += npc.netOffset;
				int num303 = Dust.NewDust(new Vector2(npc.position.X - 4f, npc.position.Y + (float)npc.height - 8f), npc.width + 8, 24, 32, 0f, npc.velocity.Y / 2f);
				Main.dust[num303].velocity.X *= 0.4f;
				Main.dust[num303].velocity.Y *= -1f;
				if (Main.rand.Next(2) == 0)
				{
					Main.dust[num303].noGravity = true;
					Dust dust = Main.dust[num303];
					dust.scale += 0.2f;
				}
				npc.position -= npc.netOffset;
				break;
			}
			default: return;
		}
		handled = true;
	}

	static partial void ServiceStyle19(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 1900 || id > 1999) return;
		switch (id)
		{
			case 1900:
			{
				int num = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], 31, 10, 0f, Main.myPlayer);
				Main.projectile[num].ai[0] = 2f;
				Main.projectile[num].timeLeft = 300;
				Main.projectile[num].friendly = false;
				NetMessage.SendData(27, -1, -1, null, num);
				result.IntValue = num;
				break;
			}
			default: return;
		}
		handled = true;
	}
}
