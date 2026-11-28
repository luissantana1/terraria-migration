using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// NPC AI style 111 (DD2 lightning bug), the host side of rust/crates/terraria_rs/src/npc/ai_111.rs (ids 11100..11199).
// The bodies are the pristine statements of NPC.AI_111_DD2LightningBug (NPC.cs 67045).
internal static unsafe partial class NpcBridge
{
	private const int Style111PresentationBodyDust = 11100, Style111PresentationSparks = 11101, Style111PresentationSpawnSound = 11102, Style111PresentationFadeDust = 11103;
	private const int Style111ServiceTarget = 11100;

	static partial void PresentationStyle111(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style111PresentationBodyDust:
			{
				// `position += netOffset` is applied by the native side around this block.
				Vector2 vector = npc.position;
				if (npc.direction == -1) vector.X += npc.width / 2;
				Dust dust = Dust.NewDustDirect(vector, npc.width / 2, npc.height, 272);
				dust.scale = 0.65f;
				dust.velocity.Y -= 0.8f;
				if (dust.velocity.X * (float)npc.direction > 0f) dust.velocity.X *= -1f;
				if (dust.velocity.Y > 0f) dust.velocity *= -0.5f;
				handled = true;
				return;
			}
			case Style111PresentationSparks:
			{
				Vector2 vector2 = (Main.rand.NextFloat() * ((float)System.Math.PI * 2f)).ToRotationVector2();
				Dust dust2 = Dust.NewDustPerfect(npc.Center, 272, vector2);
				dust2.velocity *= 1.1f;
				dust2.noGravity = true;
				dust2.customData = npc;
				Dust dust3 = Dust.NewDustPerfect(npc.Center, 272, vector2);
				dust3.velocity *= 1.5f;
				dust3.noGravity = true;
				dust3.customData = npc;
				handled = true;
				return;
			}
			case Style111PresentationSpawnSound:
				SoundEngine.PlayTrackedSound(SoundID.DD2_EtherianPortalSpawnEnemy, npc.Center);
				handled = true;
				return;
			case Style111PresentationFadeDust:
			{
				int num15 = c.Ints[1];
				int maxValue = c.Ints[2];
				float num16 = c.Floats[0];
				for (int i = 0; i < num15; i++)
				{
					if (Main.rand.Next(maxValue) == 0)
					{
						Dust dust4 = Dust.NewDustDirect(npc.position, npc.width, npc.height, 27, npc.velocity.X * 1f, 0f, 100);
						dust4.scale = 0.55f;
						dust4.fadeIn = 0.7f;
						dust4.velocity *= 0.1f * num16;
						dust4.velocity += npc.velocity;
					}
				}
				handled = true;
				return;
			}
		}
	}

	static partial void ServiceStyle111(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style111ServiceTarget) return;
		NPCUtils.TargetClosestOldOnesInvasion(npc);
		handled = true;
	}
}
