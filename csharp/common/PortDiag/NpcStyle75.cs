using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 75 (riders and mounted parts): the host half of rust/crates/terraria_rs/src/npc/ai_075.rs
// (presentation ids 7500..7502, service ids 7500..7506). Bodies are the pristine NPC.AI() statements (NPC.cs 35872)
// for the sounds, the core's dust and every read or write of the mount and the saucer's children.
internal static unsafe partial class NpcBridge
{
	private const int Style75PItem39 = 7500, Style75PItem12 = 7501, Style75PCoreDust = 7502;
	private const int Style75SMount = 7500, Style75SMountPose = 7501, Style75SChildren = 7502, Style75SMountWrite = 7503, Style75SDamage = 7504, Style75SHitEffect = 7505, Style75STransform = 7506;

	static partial void PresentationStyle75(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style75PItem39:
				SoundEngine.PlaySound(SoundID.Item39, npc.Center);
				break;
			case Style75PItem12:
				SoundEngine.PlaySound(SoundID.Item12, npc.Center);
				break;
			case Style75PCoreDust:
				switch (c.Ints[1])
				{
					case 0:
					{
						int num1158 = Dust.NewDust(-1f * Vector2.UnitX * Main.rand.Next(50, 70) + npc.Center + Vector2.UnitY * Main.rand.Next(15, 30), 4, 16, (Main.rand.Next(4) != 0) ? 31 : 228, 0f, 0f, 100, default, 1.2f);
						Main.dust[num1158].velocity = new Vector2(-1f * (float)Main.rand.NextDouble() * 3f, 1f).RotatedBy((Main.rand.NextDouble() - 0.5) * 0.7853981852531433);
						Dust dust = Main.dust[num1158];
						dust.velocity *= 0.5f;
						Main.dust[num1158].velocity.Y = 0f - System.Math.Abs(Main.dust[num1158].velocity.Y);
						break;
					}
					case 1:
					{
						int num1159 = Dust.NewDust(Vector2.UnitX * Main.rand.Next(50, 70) + npc.Center + Vector2.UnitY * Main.rand.Next(15, 30), 4, 16, (Main.rand.Next(4) != 0) ? 31 : 228, 0f, 0f, 100, default, 1.2f);
						Main.dust[num1159].velocity = new Vector2((float)Main.rand.NextDouble() * 3f, 1f).RotatedBy((Main.rand.NextDouble() - 0.5) * 0.7853981852531433);
						Dust dust = Main.dust[num1159];
						dust.velocity *= 0.5f;
						Main.dust[num1159].velocity.Y = 0f - System.Math.Abs(Main.dust[num1159].velocity.Y);
						break;
					}
					case 2:
					{
						int num1160 = Dust.NewDust(-1f * Vector2.UnitX * Main.rand.Next(30, 60) + npc.Center + Vector2.UnitY * Main.rand.Next(-30, -10), 4, 16, (Main.rand.Next(4) != 0) ? 31 : 228, 0f, 0f, 100, default, 1.2f);
						Main.dust[num1160].velocity = new Vector2(-1f * (float)Main.rand.NextDouble() * 2f, 1f).RotatedBy((Main.rand.NextDouble() - 0.5) * 0.7853981852531433);
						Dust dust = Main.dust[num1160];
						dust.velocity *= 0.5f;
						Main.dust[num1160].velocity.Y = 0f - System.Math.Abs(Main.dust[num1160].velocity.Y);
						break;
					}
					default:
					{
						int num1161 = Dust.NewDust(Vector2.UnitX * Main.rand.Next(30, 60) + npc.Center + Vector2.UnitY * Main.rand.Next(-30, -10), 4, 16, (Main.rand.Next(4) != 0) ? 31 : 228, 0f, 0f, 100, default, 1.2f);
						Main.dust[num1161].velocity = new Vector2((float)Main.rand.NextDouble() * 2f, 1f).RotatedBy((Main.rand.NextDouble() - 0.5) * 0.7853981852531433);
						Dust dust = Main.dust[num1161];
						dust.velocity *= 0.5f;
						Main.dust[num1161].velocity.Y = 0f - System.Math.Abs(Main.dust[num1161].velocity.Y);
						break;
					}
				}
				break;
			default:
				return;
		}
		handled = true;
	}

	private static bool Style75ChildAlive(int index, int type)
	{
		return index >= 0 && index < Main.npc.Length && Main.npc[index] != null && Main.npc[index].active && Main.npc[index].type == type;
	}

	static partial void ServiceStyle75(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style75SMount:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= NpcSlots || Main.npc[i] == null) return;
				NPC m = Main.npc[i];
				PackPeer(m, i, ref PeerRow(i));
				result.IntValue = m.timeLeft;
				result.FloatValue = m.scale;
				result.BoolValue = (byte)(m.spriteDirection + 1);
				break;
			}
			case Style75SMountPose:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= NpcSlots || Main.npc[i] == null) return;
				float gfx = Main.npc[i].gfxOffY;
				result.FloatValue = Main.npc[i].rotation;
				result.IntValue = *(int*)&gfx;
				break;
			}
			case Style75SChildren:
			{
				int bits = 0;
				for (int k = 0; k < 4; k++)
				{
					if (Style75ChildAlive(c.Ints[1 + k], k < 2 ? 393 : 394)) bits |= 1 << k;
				}
				result.IntValue = bits;
				break;
			}
			case Style75SMountWrite:
			{
				int num1126 = c.Ints[1];
				if (num1126 < 0 || num1126 >= NpcSlots || Main.npc[num1126] == null) return;
				if ((c.Ints[2] & 1) != 0)
				{
					for (int num1130 = 0; num1130 < 2; num1130++)
					{
						if (Main.npc[(int)npc.localAI[num1130]].active && Main.npc[(int)npc.localAI[num1130]].type == 393)
							Main.npc[(int)npc.localAI[num1130]].netUpdate = true;
					}
					for (int num1131 = 2; num1131 < 4; num1131++)
					{
						if (Main.npc[(int)npc.localAI[num1131]].active && Main.npc[(int)npc.localAI[num1131]].type == 394)
							Main.npc[(int)npc.localAI[num1131]].netUpdate = true;
					}
				}
				if ((c.Ints[2] & 2) != 0)
				{
					Main.npc[num1126].ai[0] = c.Ints[3];
					Main.npc[num1126].ai[1] = 0f;
					Main.npc[num1126].ai[2] = 0f;
					Main.npc[num1126].ai[3] = 0f;
					Main.npc[num1126].netUpdate = true;
				}
				PackPeer(Main.npc[num1126], num1126, ref PeerRow(num1126));
				break;
			}
			case Style75SDamage:
				result.IntValue = npc.GetAttackDamage_ForProjectiles(c.Floats[0], c.Floats[1]);
				break;
			case Style75SHitEffect:
				npc.HitEffect();
				break;
			case Style75STransform:
				npc.Transform(c.Ints[1]);
				InvalidateContext();
				break;
			default:
				return;
		}
		handled = true;
	}
}
