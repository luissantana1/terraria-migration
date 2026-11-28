using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 64 (fireflies and kin): the host half of rust/crates/terraria_rs/src/npc/ai_064.rs (ids 6400..6499).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle64(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != 6400) return;
		int i3 = c.Ints[1], j3 = c.Ints[2];
		float scale = npc.scale;
		if (npc.type == 358) Lighting.AddLight(i3, j3, 0.10124999f * scale, 0.21374999f * scale, 0.225f * scale);
		else if (npc.type == 654) Lighting.AddLight(i3, j3, 0.225f * scale, 0.105000004f * scale, 0.060000002f * scale);
		else Lighting.AddLight(i3, j3, 0.109500006f * scale, 0.15f * scale, 0.0615f * scale);
		handled = true;
	}

	static partial void ServiceStyle64(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != 6400) return;
		// Type 677's repel block (flag68 true, localAI[1] <= 0).
		npc.localAI[1] = 15f;
		float num1034 = 0f;
		Vector2 zero = Vector2.Zero;
		for (int num1035 = 0; num1035 < Main.maxNPCs; num1035++)
		{
			NPC nPC5 = Main.npc[num1035];
			if (nPC5.active && nPC5.damage > 0 && !nPC5.friendly && nPC5.Hitbox.Distance(npc.Center) <= 100f)
			{
				num1034++;
				zero += npc.DirectionFrom(nPC5.Center);
			}
		}
		for (int num1036 = 0; num1036 < 255; num1036++)
		{
			Player player16 = Main.player[num1036];
			if (player16.active && player16.Hitbox.Distance(npc.Center) <= 150f)
			{
				num1034++;
				zero += npc.DirectionFrom(player16.Center);
			}
		}
		if (num1034 > 0f)
		{
			float num1037 = 2f;
			zero /= num1034;
			zero *= num1037;
			npc.velocity += zero;
			if (npc.velocity.Length() > 8f)
			{
				npc.velocity = npc.velocity.SafeNormalize(Vector2.Zero) * 8f;
			}
			npc.localAI[0] = 10f;
			npc.netUpdate = true;
		}
		handled = true;
	}
}
