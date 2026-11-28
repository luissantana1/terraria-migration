using System.Reflection;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 15 (King Slime): the host half of rust/crates/terraria_rs/src/npc/ai_015.rs. Presentation ids
// 1500..1502, service ids 1500..1501. Every body is the pristine NPC.AI_015_KingSlime code for that spot, with `this`
// as `npc`; the Main.rand draws inside them happen here, in the pristine order.
internal static unsafe partial class NpcBridge
{
	private static MethodInfo _style15FindTeleportSpot;

	static partial void PresentationStyle15(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 1500 || id > 1599) return;
		switch (id)
		{
			case 1500:
				Gore.NewGore(npc.Center + new Vector2(-40f, -npc.height / 2), npc.velocity, 734);
				break;
			case 1501:
			{
				float mult = c.Ints[1] != 0 ? 2f : 0.5f;
				for (int i = 0; i < 10; i++)
				{
					int num5 = Dust.NewDust(npc.position + Vector2.UnitX * -20f, npc.width + 40, npc.height, 4, npc.velocity.X, npc.velocity.Y, 150, new Color(78, 136, 255, 80), 2f);
					Main.dust[num5].noGravity = true;
					Main.dust[num5].velocity *= mult;
				}
				break;
			}
			case 1502:
			{
				int num8 = Dust.NewDust(npc.position, npc.width, npc.height, 4, npc.velocity.X, npc.velocity.Y, 255, new Color(0, 80, 255, 80), npc.scale * 1.2f);
				Main.dust[num8].noGravity = true;
				Main.dust[num8].velocity *= 0.5f;
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle15(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 1500 || id > 1599) return;
		switch (id)
		{
			case 1500:
			{
				if (_style15FindTeleportSpot == null) _style15FindTeleportSpot = typeof(NPC).GetMethod("AI_015_KingSlime_FindTeleportSpot", BindingFlags.Instance | BindingFlags.NonPublic);
				object[] args = { c.Ints[1] != 0, npc.localAI[1], npc.localAI[2] };
				_style15FindTeleportSpot.Invoke(npc, args);
				npc.localAI[1] = (float)args[1];
				npc.localAI[2] = (float)args[2];
				break;
			}
			case 1501:
			{
				int num11 = Main.rand.Next(1, 4);
				for (int k = 0; k < num11; k++)
				{
					int x = (int)(npc.position.X + (float)Main.rand.Next(npc.width - 32));
					int y = (int)(npc.position.Y + (float)Main.rand.Next(npc.height - 32));
					short num12 = 1;
					if (Main.expertMode && Main.rand.Next(4) == 0)
					{
						num12 = 535;
					}
					int num13 = NPC.NewNPC(npc.GetSpawnSourceForProjectileNPC(), x, y, num12);
					Main.npc[num13].SetDefaults(num12);
					Vector2 minionVelocity = Main.npc[num13].velocity;
					minionVelocity.X = (float)Main.rand.Next(-15, 16) * 0.1f;
					Main.npc[num13].velocity = minionVelocity;
					minionVelocity.Y = (float)Main.rand.Next(-30, 1) * 0.1f;
					Main.npc[num13].velocity = minionVelocity;
					Main.npc[num13].ai[0] = -1000 * Main.rand.Next(3);
					Main.npc[num13].ai[1] = -1f;
					if (Main.netMode == 2 && num13 < Main.maxNPCs)
					{
						NetMessage.SendData(23, -1, -1, null, num13);
					}
				}
				InvalidateContext();
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
