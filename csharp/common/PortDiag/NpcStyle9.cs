using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 9 (spell / fireball projectiles-as-NPCs), the host side of rust/crates/terraria_rs/src/npc/ai_009.rs
// (ids 900..=999). The bodies are the pristine NPC.AI() aiStyle 9 code at those spots, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle9(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 900: // 112/666 burst
				for (int num129 = 0; num129 < 20; num129++)
				{
					int num130 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 2f) + npc.netOffset, npc.width, npc.height, 18, 0f, 0f, 100, default(Color), 1.8f);
					Dust dust = Main.dust[num130];
					dust.velocity *= 1.3f;
					dust = Main.dust[num130];
					dust.velocity += npc.velocity;
					Main.dust[num130].noGravity = true;
				}
				break;
			case 901: // the trail loop
			{
				npc.position += npc.netOffset;
				Vector2 velocity = npc.velocity;
				for (int num133 = 0; num133 < 2; num133++)
				{
					if (npc.type == 30 || npc.type == 665)
					{
						npc.alpha = 255;
						for (int num134 = 0; num134 < 2; num134++)
						{
							int num135 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 2f), npc.width, npc.height, 27, velocity.X * 0.2f, velocity.Y * 0.2f, 100, default(Color), 1.3f);
							Main.dust[num135].noGravity = true;
							Dust dust = Main.dust[num135];
							dust.velocity *= 0.3f;
							Main.dust[num135].velocity.X -= velocity.X * 0.2f;
							Main.dust[num135].velocity.Y -= velocity.Y * 0.2f;
						}
					}
					else if (npc.type == 33)
					{
						for (int num136 = 0; num136 < 3; num136++)
						{
							float num137 = velocity.X / 3f * (float)num133;
							float num138 = velocity.Y / 3f * (float)num133;
							int num139 = 2;
							int num140 = Dust.NewDust(new Vector2(npc.position.X + (float)num139, npc.position.Y + (float)num139), npc.width - num139 * 2, npc.height - num139 * 2, 172, 0f, 0f, 100, default(Color), 1.2f);
							Main.dust[num140].noGravity = true;
							Dust dust = Main.dust[num140];
							dust.velocity *= 0.1f;
							dust = Main.dust[num140];
							dust.velocity += velocity * 0.5f;
							Main.dust[num140].position.X -= num137;
							Main.dust[num140].position.Y -= num138;
						}
						if (Main.rand.Next(5) == 0)
						{
							int num141 = 2;
							int num142 = Dust.NewDust(new Vector2(npc.position.X + (float)num141, npc.position.Y + (float)num141), npc.width - num141 * 2, npc.height - num141 * 2, 172, 0f, 0f, 100, default(Color), 0.6f);
							Dust dust = Main.dust[num142];
							dust.velocity *= 0.25f;
							dust = Main.dust[num142];
							dust.velocity += velocity * 0.5f;
						}
					}
					else if (npc.type == 112 || npc.type == 666)
					{
						int num143 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 2f), npc.width, npc.height, 18, velocity.X * 0.1f, velocity.Y * 0.1f, 80, default(Color), 1.3f);
						Dust dust = Main.dust[num143];
						dust.velocity *= 0.3f;
						Main.dust[num143].noGravity = true;
					}
					else
					{
						Lighting.AddLight((int)((npc.position.X + (float)(npc.width / 2)) / 16f), (int)((npc.position.Y + (float)(npc.height / 2)) / 16f), 1f, 0.3f, 0.1f);
						int num144 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + 2f), npc.width, npc.height, 6, velocity.X * 0.2f, velocity.Y * 0.2f, 100, default(Color), 2f);
						Main.dust[num144].noGravity = true;
						Main.dust[num144].velocity.X *= 0.3f;
						Main.dust[num144].velocity.Y *= 0.3f;
					}
				}
				npc.position -= npc.netOffset;
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle9(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 900: result.IntValue = (NPC.AnyNPCs(35) ? 1 : 0) | (NPC.AnyNPCs(113) ? 2 : 0); break;
			case 901: result.IntValue = npc.GetAttackDamage_CappedAtMaster(c.Floats[0]); break;
			default: return;
		}
		handled = true;
	}
}
