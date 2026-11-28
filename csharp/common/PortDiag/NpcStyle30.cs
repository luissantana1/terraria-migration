using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 30 (Retinazer), the host side of rust/crates/terraria_rs/src/npc/ai_030.rs (ids 3000..=3099). The bodies
// are the pristine NPC.AI() aiStyle 30 code at those spots, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle30(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 3000:
			{
				int num429 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + (float)npc.height * 0.25f), npc.width, (int)((float)npc.height * 0.5f), 5, npc.velocity.X, 2f);
				Main.dust[num429].velocity.X *= 0.5f;
				Main.dust[num429].velocity.Y *= 0.1f;
				break;
			}
			case 3001:
				SoundEngine.PlaySound(3, (int)npc.position.X, (int)npc.position.Y);
				for (int num449 = 0; num449 < 2; num449++)
				{
					Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 143);
					Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 7);
					Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 6);
				}
				for (int num450 = 0; num450 < 20; num450++)
				{
					Dust.NewDust(npc.position, npc.width, npc.height, 5, (float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f);
				}
				SoundEngine.PlaySound(15, (int)npc.position.X, (int)npc.position.Y, 0);
				break;
			case 3002:
				npc.HitSound = SoundID.NPCHit4;
				break;
			case 3003:
				Dust.NewDust(npc.position, npc.width, npc.height, 5, (float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f);
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle30(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 3000:
			{
				bool dead2 = c.Ints[1] != 0;
				if (Main.netMode != 1 && !Main.IsItDay() && !dead2 && npc.timeLeft < 10)
				{
					for (int num430 = 0; num430 < Main.maxNPCs; num430++)
					{
						if (num430 != npc.whoAmI && Main.npc[num430].active && (Main.npc[num430].type == 125 || Main.npc[num430].type == 126))
						{
							npc.DiscourageDespawn(Main.npc[num430].timeLeft - 1);
						}
					}
				}
				int bits = 0;
				if (NPC.IsMechQueenUp)
				{
					NPC nPC = Main.npc[NPC.mechQueen];
					Vector2 mechQueenCenter = nPC.GetMechQueenCenter();
					Vector2 vector37 = new Vector2(-150f, -250f);
					vector37 *= 0.75f;
					float num431 = nPC.velocity.X * 0.025f;
					Vector2 vector36 = mechQueenCenter + vector37;
					vector36 = vector36.RotatedBy(num431, mechQueenCenter);
					bits |= 1;
					float x = vector36.X;
					result.IntValue = *(int*)&x;
					result.FloatValue = vector36.Y;
				}
				if (NPC.npcsFoundForCheckActive[135]) bits |= 2;
				result.BoolValue = (byte)bits;
				break;
			}
			case 3001: result.IntValue = npc.GetAttackDamage_ForProjectiles(c.Floats[0], c.Floats[1]); break;
			default: return;
		}
		handled = true;
	}
}
