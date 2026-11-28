using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 31 (Spazmatism): the host half of rust/crates/terraria_rs/src/npc/ai_031.rs (ids 3100..3199). Each body
// is the pristine NPC.AI aiStyle == 31 code for that spot, with `this` as `npc`; draws inside happen here in order.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle31(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 3100 || id > 3199) return;
		switch (id)
		{
			case 3100: // eye dust
			{
				int num473 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + (float)npc.height * 0.25f), npc.width, (int)((float)npc.height * 0.5f), 5, npc.velocity.X, 2f);
				Main.dust[num473].velocity.X *= 0.5f;
				Main.dust[num473].velocity.Y *= 0.1f;
				break;
			}
			case 3101: // phase-change burst
				SoundEngine.PlaySound(3, (int)npc.position.X, (int)npc.position.Y);
				for (int num491 = 0; num491 < 2; num491++)
				{
					Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 144);
					Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 7);
					Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 6);
				}
				for (int num492 = 0; num492 < 20; num492++)
				{
					Dust.NewDust(npc.position, npc.width, npc.height, 5, (float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f);
				}
				SoundEngine.PlaySound(15, (int)npc.position.X, (int)npc.position.Y, 0);
				break;
			case 3102: // spin dust
				Dust.NewDust(npc.position, npc.width, npc.height, 5, (float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f);
				break;
			case 3103:
				npc.HitSound = SoundID.NPCHit4;
				break;
			case 3104:
				SoundEngine.PlaySound(SoundID.Item34, npc.position);
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle31(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 3100 || id > 3199) return;
		switch (id)
		{
			case 3100: // IsMechQueenUp and vector42
			{
				bool up = NPC.IsMechQueenUp;
				result.BoolValue = B(up);
				if (up)
				{
					NPC nPC2 = Main.npc[NPC.mechQueen];
					Vector2 mechQueenCenter2 = nPC2.GetMechQueenCenter();
					Vector2 vector43 = new Vector2(150f, -250f);
					vector43 *= 0.75f;
					float num475 = nPC2.velocity.X * 0.025f;
					Vector2 vector42 = mechQueenCenter2 + vector43;
					vector42 = vector42.RotatedBy(num475, mechQueenCenter2);
					result.FloatValue = vector42.X;
					result.IntValue = BitConverter.SingleToInt32Bits(vector42.Y);
				}
				break;
			}
			case 3101: // DiscourageDespawn from the other twins
				for (int num474 = 0; num474 < Main.maxNPCs; num474++)
				{
					if (num474 != npc.whoAmI && Main.npc[num474].active && (Main.npc[num474].type == 125 || Main.npc[num474].type == 126))
					{
						npc.DiscourageDespawn(Main.npc[num474].timeLeft - 1);
					}
				}
				break;
			case 3102:
				result.IntValue = npc.GetAttackDamage_ForProjectiles(c.Floats[0], c.Floats[1]);
				break;
			case 3103: // CanHit / half-centre for a target outside the context table
			{
				Player player = Main.player[npc.target];
				result.BoolValue = B(Collision.CanHit(npc.position, npc.width, npc.height, player.position, player.width, player.height));
				result.FloatValue = player.position.X + (float)(player.width / 2);
				result.IntValue = BitConverter.SingleToInt32Bits(player.position.Y + (float)(player.height / 2));
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
