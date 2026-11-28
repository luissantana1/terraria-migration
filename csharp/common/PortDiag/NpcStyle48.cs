using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 48 (Golem's free head), the host side of rust/crates/terraria_rs/src/npc/ai_048.rs (ids 4800..4899).
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle48(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != 4800) return;
		// position already carries netOffset (the native side shifts it around this call).
		int num779 = c.Ints[1];
		Vector2 vector88 = npc.Bottom + new Vector2((float)(num779 * 22) * npc.scale, -22f * npc.scale);
		Dust dust7 = Dust.NewDustPerfect(vector88, 228, (MathF.PI / 2f + -MathF.PI / 2f * (float)num779 + Main.rand.NextFloatDirection() * (MathF.PI / 4f)).ToRotationVector2() * (2f + Main.rand.NextFloat()));
		dust7.velocity += npc.velocity;
		dust7.noGravity = true;
		dust7 = Dust.NewDustPerfect(npc.Bottom + new Vector2(Main.rand.NextFloatDirection() * 6f * npc.scale, (Main.rand.NextFloat() * -4f - 8f) * npc.scale), 228, Vector2.UnitY * (2f + Main.rand.NextFloat()));
		dust7.fadeIn = 0f;
		dust7.scale = 0.7f + Main.rand.NextFloat() * 0.5f;
		dust7.noGravity = true;
		dust7.velocity += npc.velocity;
		handled = true;
	}

	static partial void ServiceStyle48(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 4800: // balance, the target's temple/jungle zone, NPC.golemBoss (peer row refreshed)
			{
				result.FloatValue = npc.GetMyBalance();
				int t = npc.target;
				if (t < 0 || t >= Main.player.Length || Main.player[t] == null) return;
				result.BoolValue = B(Main.player[t].ZoneLihzhardTemple || Main.player[t].ZoneJungle);
				result.IntValue = NPC.golemBoss;
				Style55RefreshPeer(NPC.golemBoss);
				handled = true;
				return;
			}
			case 4801: // a laser with a 300-tick life
			{
				int num778 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], c.Ints[1], c.Ints[2], 0f, Main.myPlayer);
				Main.projectile[num778].timeLeft = 300;
				handled = true;
				return;
			}
		}
	}
}
