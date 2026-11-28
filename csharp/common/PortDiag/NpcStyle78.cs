using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 78 (Moon Lord hands), the host side of rust/crates/terraria_rs/src/npc/ai_078.rs (service ids 7800..7899;
// no presentation ids). Each body is the pristine NPC.AI_078_MoonLordHands code for that spot, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle78(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle78(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 7800 || id > 7899) return;
		switch (id)
		{
			case 7800:
			{
				int core = (int)npc.ai[3];
				if (core < 0 || core >= Main.npc.Length || Main.npc[core] == null) return;
				if (!Main.npc[core].active || Main.npc[core].type != 398)
				{
					npc.life = 0;
					npc.HitEffect();
					npc.active = false;
					InvalidateContext();
				}
				Vector2 center = Main.npc[core].Center;
				float y = center.Y;
				result.FloatValue = center.X;
				result.IntValue = *(int*)&y;
				break;
			}
			case 7801:
				npc.PopAllAttachedProjectilesAndTakeDamageForThem();
				break;
			case 7802:
			{
				int num14 = Player.FindClosest(npc.position, npc.width, npc.height);
				Vector2 vector15 = Vector2.Normalize(Main.player[num14].Center - (npc.Center + Vector2.UnitY * -350f));
				if (float.IsNaN(vector15.X) || float.IsNaN(vector15.Y)) vector15 = Vector2.UnitY;
				vector15 *= 12f;
				for (int j = 0; j < 1000; j++)
				{
					Projectile projectile = Main.projectile[j];
					if (projectile.active && projectile.type == 454 && projectile.ai[1] == (float)npc.whoAmI && projectile.ai[0] != -1f)
					{
						projectile.ai[0] = -1f;
						projectile.velocity = vector15;
						projectile.netUpdate = true;
						NetMessage.SendData(27, -1, -1, null, j);
					}
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
