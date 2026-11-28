using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 90: the host half of rust/crates/terraria_rs/src/npc/ai_090.rs. Services 9000..9001; bodies are the
// pristine aiStyle 90 code, `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle90(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle90(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id == 9000)
		{
			result.FloatValue = npc.GetKnockbackMultiplier_ScaledByDifficulty(c.Floats[0]);
			handled = true;
		}
		else if (id == 9001)
		{
			for (int num1332 = 0; num1332 < Main.maxNPCs; num1332++)
			{
				if (num1332 != npc.whoAmI && Main.npc[num1332].active && Main.npc[num1332].type == npc.type)
				{
					Vector2 vector177 = Main.npc[num1332].Center - npc.Center;
					if (vector177.Length() < (float)(npc.width + npc.height))
					{
						vector177.Normalize();
						vector177 *= -0.1f;
						npc.velocity += vector177;
						NPC nPC3 = Main.npc[num1332];
						nPC3.velocity -= vector177;
					}
				}
			}
			InvalidateContext();
			handled = true;
		}
	}
}
