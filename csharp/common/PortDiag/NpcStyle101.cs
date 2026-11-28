using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 101 (Ancient Doom 523), the host side of rust/crates/terraria_rs/src/npc/ai_101.rs (ids 10100..=10199).
// Pristine statements of the aiStyle == 101 block (NPC.cs 40502).
internal static unsafe partial class NpcBridge
{
	private const int Style101PresentationDust = 10100;
	private const int Style101ServiceHitEffect = 10100;

	static partial void PresentationStyle101(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style101PresentationDust) return;
		if (Main.rand.Next(6) == 0)
		{
			Vector2 vector207 = Vector2.UnitY.RotatedByRandom(6.2831854820251465);
			Dust dust21 = Main.dust[Dust.NewDust(npc.Center - vector207 * 20f, 0, 0, 27)];
			dust21.noGravity = true;
			dust21.position = npc.Center - vector207 * Main.rand.Next(10, 21) * npc.scale;
			dust21.velocity = vector207.RotatedBy(1.5707963705062866) * 4f;
			dust21.scale = 0.5f + Main.rand.NextFloat();
			dust21.fadeIn = 0.5f;
		}
		if (Main.rand.Next(6) == 0)
		{
			Vector2 vector208 = Vector2.UnitY.RotatedByRandom(6.2831854820251465);
			Dust dust22 = Main.dust[Dust.NewDust(npc.Center - vector208 * 30f, 0, 0, 240)];
			dust22.noGravity = true;
			dust22.position = npc.Center - vector208 * 20f * npc.scale;
			dust22.velocity = vector208.RotatedBy(-1.5707963705062866) * 2f;
			dust22.scale = 0.5f + Main.rand.NextFloat();
			dust22.fadeIn = 0.5f;
		}
		if (Main.rand.Next(6) == 0)
		{
			Vector2 vector209 = Vector2.UnitY.RotatedByRandom(6.2831854820251465);
			Dust dust23 = Main.dust[Dust.NewDust(npc.Center - vector209 * 30f, 0, 0, 240)];
			dust23.position = npc.Center - vector209 * 20f * npc.scale;
			dust23.velocity = Vector2.Zero;
			dust23.scale = 0.5f + Main.rand.NextFloat();
			dust23.fadeIn = 0.5f;
			dust23.noLight = true;
		}
		handled = true;
	}

	static partial void ServiceStyle101(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style101ServiceHitEffect) return;
		npc.HitEffect(c.Ints[1], c.Floats[0]);
		handled = true;
	}
}
