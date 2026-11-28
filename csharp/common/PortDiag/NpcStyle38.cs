using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 38 (snowman gangsters): the host half of rust/crates/terraria_rs/src/npc/ai_038.rs. Service ids
// 3800..3801; the bodies are the pristine `aiStyle == 38` code with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	static partial void ServiceStyle38(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 3800 || id > 3899) return;
		switch (id)
		{
			case 3800: // type 143 shot
			{
				int num590 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], 0f, 110, 25, 0f, Main.myPlayer);
				Main.projectile[num590].ai[0] = 2f;
				Main.projectile[num590].timeLeft = 300;
				Main.projectile[num590].friendly = false;
				NetMessage.SendData(27, -1, -1, null, num590);
				break;
			}
			case 3801: // type 145 snowball at ai[2] == 8
			{
				if (npc.target < 0 || npc.target >= Main.player.Length) return;
				float num591 = 10f;
				Vector2 vector64 = new Vector2(npc.position.X + (float)npc.width * 0.5f - (float)(npc.direction * 12), npc.position.Y + (float)npc.height * 0.25f);
				float num592 = Main.player[npc.target].position.X + (float)(Main.player[npc.target].width / 2) - vector64.X;
				float num593 = Main.player[npc.target].position.Y - vector64.Y;
				float num594 = (float)Math.Sqrt(num592 * num592 + num593 * num593);
				num594 = num591 / num594;
				num592 *= num594;
				num593 *= num594;
				int num597 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vector64.X, vector64.Y, num592, num593, 109, 35, 0f, Main.myPlayer);
				Main.projectile[num597].ai[0] = 2f;
				Main.projectile[num597].timeLeft = 300;
				Main.projectile[num597].friendly = false;
				NetMessage.SendData(27, -1, -1, null, num597);
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
