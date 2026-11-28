using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 100, the host side of rust/crates/terraria_rs/src/npc/ai_100.rs (ids 10000..=10099). Bodies are the
// pristine code for that spot; their Main.rand draws happen here, in order.
internal static unsafe partial class NpcBridge
{
	private const int Style100PresentationBurst = 10000, Style100PresentationTrail = 10001, Style100PresentationHitEffect = 10002;

	static partial void PresentationStyle100(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style100PresentationBurst:
				for (int i = 0; i < 13; i++)
				{
					int num = Dust.NewDust(npc.position, npc.width, npc.height, 261, npc.velocity.X * 0.5f, npc.velocity.Y * 0.5f, 90, default(Color), 2.5f);
					Main.dust[num].noGravity = true;
					Main.dust[num].fadeIn = 1f;
					Dust dust = Main.dust[num];
					dust.velocity *= 4f;
					Main.dust[num].noLight = true;
				}
				handled = true;
				return;
			case Style100PresentationTrail:
			{
				int num = Dust.NewDust(npc.position, npc.width, npc.height, 261, npc.velocity.X * 0.5f, npc.velocity.Y * 0.5f, 90, default(Color), 2.5f);
				Main.dust[num].noGravity = true;
				Dust dust = Main.dust[num];
				dust.velocity *= 0.2f;
				Main.dust[num].fadeIn = 0.4f;
				if (Main.rand.Next(6) == 0)
				{
					dust = Main.dust[num];
					dust.velocity *= 5f;
					Main.dust[num].noLight = true;
				}
				else
				{
					Main.dust[num].velocity = npc.DirectionFrom(Main.dust[num].position) * Main.dust[num].velocity.Length();
				}
				handled = true;
				return;
			}
			case Style100PresentationHitEffect:
				npc.HitEffect(0, 9999.0);
				handled = true;
				return;
		}
	}
}
