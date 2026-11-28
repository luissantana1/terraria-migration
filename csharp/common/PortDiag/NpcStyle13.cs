using Microsoft.Xna.Framework;
using Terraria.GameContent;

namespace Terraria.PortDiag;

// NPC AI style 13 (anchored plants), the host side of rust/crates/terraria_rs/src/npc/ai_013.rs (service ids
// 1300..=1302). The bodies are the pristine statements of the aiStyle == 13 block of NPC.AI() (NPC.cs 22736).
internal static unsafe partial class NpcBridge
{
	private const int Style13ServiceAnchor = 1300, Style13ServiceShoot101 = 1301, Style13ServiceSpawn261 = 1302;

	static partial void PresentationStyle13(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle13(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style13ServiceAnchor:
			{
				int num217 = c.Ints[1], num218 = c.Ints[2];
				if (Main.tile[num217, num218] == null)
				{
					Main.tile[num217, num218] = new Tile();
				}
				if (!Main.tile[num217, num218].active())
				{
					npc.life = -1;
					npc.HitEffect();
					npc.active = false;
					result.BoolValue = 0;
				}
				else
				{
					FixExploitManEaters.ProtectSpot(num217, num218);
					result.BoolValue = 1;
				}
				break;
			}
			case Style13ServiceShoot101:
			{
				int attackDamage_ForProjectiles2 = npc.GetAttackDamage_ForProjectiles(22f, 17.6f);
				int num225 = 96;
				int num226 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], num225, attackDamage_ForProjectiles2, 0f, Main.myPlayer);
				Main.projectile[num226].timeLeft = 300;
				break;
			}
			case Style13ServiceSpawn261:
			{
				int num229 = NPC.NewNPC(npc.GetSpawnSourceForProjectileNPC(), (int)npc.Center.X, (int)npc.Center.Y, 261);
				Main.npc[num229].velocity = new Vector2(c.Floats[0], c.Floats[1]);
				Main.npc[num229].netUpdate = true;
				InvalidateContext();
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
