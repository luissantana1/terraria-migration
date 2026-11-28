using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 99 (falling bursters), the host side of rust/crates/terraria_rs/src/npc/ai_099.rs (ids
// 9900..9999).
internal static unsafe partial class NpcBridge
{
	private const int Style99PresentationHitEffect = 9900, Style99PresentationDust519 = 9901;

	static partial void PresentationStyle99(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style99PresentationHitEffect:
				StyleKitHitEffect(npc, ref c);
				handled = true;
				return;
			case Style99PresentationDust519:
			{
				if (c.Ints[1] != 0)
				{
					for (int num1445 = 0; num1445 < 13; num1445++)
					{
						int num1446 = Dust.NewDust(npc.position, npc.width, npc.height, 6, npc.velocity.X * 0.5f, npc.velocity.Y * 0.5f, 90, default(Color), 2.5f);
						Main.dust[num1446].noGravity = true;
						Main.dust[num1446].fadeIn = 1f;
						Dust dust = Main.dust[num1446];
						dust.velocity *= 4f;
						Main.dust[num1446].noLight = true;
					}
				}
				for (int num1447 = 0; num1447 < 3; num1447++)
				{
					if (Main.rand.Next(3) < 2)
					{
						int num1448 = Dust.NewDust(npc.position, npc.width, npc.height, 6, npc.velocity.X * 0.5f, npc.velocity.Y * 0.5f, 90, default(Color), 2.5f);
						Main.dust[num1448].noGravity = true;
						Dust dust = Main.dust[num1448];
						dust.velocity *= 0.2f;
						Main.dust[num1448].fadeIn = 1f;
						if (Main.rand.Next(6) == 0)
						{
							dust = Main.dust[num1448];
							dust.velocity *= 30f;
							Main.dust[num1448].noGravity = false;
							Main.dust[num1448].noLight = true;
						}
						else
						{
							Main.dust[num1448].velocity = npc.DirectionFrom(Main.dust[num1448].position) * Main.dust[num1448].velocity.Length();
						}
					}
				}
				handled = true;
				return;
			}
		}
	}
}
