using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 97 (Nebula Floater 420), the host side of rust/crates/terraria_rs/src/npc/ai_097.rs (ids 9700..=9799).
// Pristine statements of the aiStyle == 97 block (NPC.cs 39895).
internal static unsafe partial class NpcBridge
{
	private const int Style97PresentationPoof = 9700;
	private const int Style97ServiceTeleport = 9700;

	static partial void PresentationStyle97(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style97PresentationPoof) return;
		SoundEngine.PlaySound(SoundID.Item8, npc.Center);
		for (int num1408 = 0; num1408 < 20; num1408++)
		{
			int num1409 = Dust.NewDust(npc.position, npc.width, npc.height, 242);
			Dust dust = Main.dust[num1409];
			dust.velocity *= 3f;
			Main.dust[num1409].noGravity = true;
			Main.dust[num1409].scale = 2.5f;
		}
		handled = true;
	}

	static partial void ServiceStyle97(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style97ServiceTeleport) return;
		int num1407 = 30;
		Point point10 = Main.player[npc.target].Center.ToTileCoordinates();
		Vector2 chosenTile = Vector2.Zero;
		if (npc.AI_AttemptToFindTeleportSpot(ref chosenTile, point10.X, point10.Y, 20, 12, 1, solidTileCheckCentered: true, teleportInAir: true))
		{
			npc.ai[1] = 20f;
			npc.ai[2] = chosenTile.X;
			npc.ai[3] = chosenTile.Y;
			bool flag108 = true;
			for (int num1415 = 0; num1415 < 1000; num1415++)
			{
				Projectile projectile = Main.projectile[num1415];
				if (projectile.active && projectile.type == 574 && projectile.ai[1] == (float)npc.whoAmI && !(projectile.ai[0] >= 0f))
				{
					flag108 = false;
					break;
				}
			}
			if (flag108)
			{
				for (int num1416 = 0; num1416 < 1000; num1416++)
				{
					Projectile projectile2 = Main.projectile[num1416];
					if (projectile2.active && projectile2.type == 574 && projectile2.ai[1] == (float)npc.whoAmI)
					{
						projectile2.ai[0] -= num1407;
					}
				}
			}
		}
		npc.netUpdate = true;
		handled = true;
	}
}
