using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 69 (Duke Fishron): the host half of rust/crates/terraria_rs/src/npc/ai_069.rs. Presentation ids
// 6900..6901 and service id 6900 (the style 69 block of npc.rs). Every body is the pristine NPC.AI_069_DukeFishron code
// for that spot, with `this` as `npc` (`center` is npc.Center: the AI has not moved the NPC at these points).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle69(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 6900 || id > 6999) return;
		switch (id)
		{
			case 6900: // state -1: the roar ring
			{
				int num25 = 36;
				for (int i = 0; i < num25; i++)
				{
					Vector2 vector = (Vector2.Normalize(npc.velocity) * new Vector2((float)npc.width / 2f, npc.height) * 0.75f * 0.5f).RotatedBy((float)(i - (num25 / 2 - 1)) * (MathF.PI * 2f) / (float)num25) + npc.Center;
					Vector2 vector2 = vector - npc.Center;
					int num26 = Dust.NewDust(vector + vector2, 0, 0, 172, vector2.X * 2f, vector2.Y * 2f, 100, default(Color), 1.4f);
					Main.dust[num26].noGravity = true;
					Main.dust[num26].noLight = true;
					Main.dust[num26].velocity = Vector2.Normalize(vector2) * 3f;
				}
				break;
			}
			case 6901: // states 1, 6, 11: the dash dust
			{
				Vector2 center = npc.Center;
				int num29 = 7;
				for (int j = 0; j < num29; j++)
				{
					Vector2 vector4 = (Vector2.Normalize(npc.velocity) * new Vector2((float)(npc.width + 50) / 2f, npc.height) * 0.75f).RotatedBy((double)(j - (num29 / 2 - 1)) * Math.PI / (double)(float)num29) + center;
					Vector2 vector5 = ((float)(Main.rand.NextDouble() * 3.1415927410125732) - MathF.PI / 2f).ToRotationVector2() * Main.rand.Next(3, 8);
					int num30 = Dust.NewDust(vector4 + vector5, 0, 0, 172, vector5.X * 2f, vector5.Y * 2f, 100, default(Color), 1.4f);
					Main.dust[num30].noGravity = true;
					Main.dust[num30].noLight = true;
					Main.dust[num30].velocity /= 4f;
					Main.dust[num30].velocity -= npc.velocity;
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle69(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 6900 || id > 6999) return;
		switch (id)
		{
			case 6900: // state 7: the sharknado sharkron (netMode != 1 checked natively)
			{
				float num18 = 6f;
				Vector2 center = npc.Center;
				Vector2 vector12 = Vector2.Normalize(npc.velocity) * (npc.width + 20) / 2f + center;
				int num36 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)vector12.X, (int)vector12.Y + 45, 371);
				Main.npc[num36].target = npc.target;
				Main.npc[num36].velocity = Vector2.Normalize(npc.velocity).RotatedBy(MathF.PI / 2f * (float)npc.direction) * num18;
				Main.npc[num36].netUpdate = true;
				Main.npc[num36].ai[3] = (float)Main.rand.Next(80, 121) / 100f;
				result.IntValue = num36;
				InvalidateContext();
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
