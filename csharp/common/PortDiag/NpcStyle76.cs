using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 76 (Martian Saucer core, NPC.cs 36456): the host half of rust/crates/terraria_rs/src/npc/ai_076.rs (ids
// 7600..). Bodies are the pristine statements, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	private const int Style76PresentationRaySound = 7600;
	private const int Style76ServiceSpawn = 7600;

	static partial void PresentationStyle76(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style76PresentationRaySound:
				SoundEngine.PlaySound(SoundID.Item12, npc.Center);
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle76(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style76ServiceSpawn:
			{
				int whoAmI = npc.whoAmI;
				int[] array4 = new int[4];
				int num1162 = 0;
				for (int num1163 = 0; num1163 < 2; num1163++)
				{
					int num1164 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X + num1163 * 300 - 150, (int)npc.Center.Y, 393, whoAmI);
					Main.npc[num1164].ai[1] = num1163;
					Main.npc[num1164].netUpdate = true;
					array4[num1162++] = num1164;
				}
				for (int num1165 = 0; num1165 < 2; num1165++)
				{
					int num1166 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X + num1165 * 300 - 150, (int)npc.Center.Y, 394, whoAmI);
					Main.npc[num1166].ai[1] = num1165;
					Main.npc[num1166].netUpdate = true;
					array4[num1162++] = num1166;
				}
				int num1167 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X, (int)npc.Center.Y, 392, whoAmI);
				Main.npc[num1167].ai[0] = whoAmI;
				Main.npc[num1167].netUpdate = true;
				for (int num1168 = 0; num1168 < 4; num1168++)
				{
					Main.npc[array4[num1168]].ai[0] = whoAmI;
				}
				for (int num1169 = 0; num1169 < 4; num1169++)
				{
					Main.npc[num1167].localAI[num1169] = array4[num1169];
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
