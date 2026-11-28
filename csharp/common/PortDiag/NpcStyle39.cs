using Microsoft.Xna.Framework;
using Terraria.Audio;

namespace Terraria.PortDiag;

// NPC AI style 39 (tortoises and rollers), the host side of rust/crates/terraria_rs/src/npc/ai_039.rs (ids
// 3900..3999). The bodies are the pristine statements of the `aiStyle == 39` block (NPC.cs 29356).
internal static unsafe partial class NpcBridge
{
	private const int Style39PresentationDust154 = 3900, Style39PresentationDust417 = 3901, Style39PresentationRollFx = 3902;
	private const int Style39ServiceKnockback = 3900, Style39ServiceDamage = 3901;

	static partial void PresentationStyle39(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style39PresentationDust154:
			{
				npc.position += npc.netOffset;
				int num603 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 67, npc.velocity.X * 0.5f, npc.velocity.Y * 0.5f, 90, default(Color), 1.5f);
				Main.dust[num603].noGravity = true;
				Dust dust = Main.dust[num603];
				dust.velocity *= 0.2f;
				npc.position -= npc.netOffset;
				handled = true;
				return;
			}
			case Style39PresentationDust417:
			{
				npc.position += npc.netOffset;
				int num622 = Dust.NewDust(npc.Center - new Vector2(30f), 60, 60, 6, npc.velocity.X * 0.5f, npc.velocity.Y * 0.5f, 90, default(Color), 1.5f);
				Main.dust[num622].noGravity = true;
				Dust dust = Main.dust[num622];
				dust.velocity *= 0.2f;
				Main.dust[num622].fadeIn = 1f;
				npc.position -= npc.netOffset;
				handled = true;
				return;
			}
			case Style39PresentationRollFx:
			{
				npc.position += npc.netOffset;
				if (npc.ai[3] == 1f)
				{
					Vector2 vector68 = npc.Center - new Vector2(50f);
					for (int num623 = 0; num623 < 32; num623++)
					{
						int num624 = Dust.NewDust(vector68, 100, 100, 6, 0f, 0f, 100, default(Color), 2.5f);
						Main.dust[num624].noGravity = true;
						Dust dust = Main.dust[num624];
						dust.velocity *= 3f;
						num624 = Dust.NewDust(vector68, 100, 100, 6, 0f, 0f, 100, default(Color), 1.5f);
						dust = Main.dust[num624];
						dust.velocity *= 2f;
						Main.dust[num624].noGravity = true;
					}
					for (int num625 = 0; num625 < 4; num625++)
					{
						int num626 = Gore.NewGore(vector68 + new Vector2((float)(50 * Main.rand.Next(100)) / 100f, (float)(50 * Main.rand.Next(100)) / 100f) - Vector2.One * 10f, default(Vector2), Main.rand.Next(61, 64));
						Gore gore = Main.gore[num626];
						gore.velocity *= 0.3f;
						Main.gore[num626].velocity.X += (float)Main.rand.Next(-10, 11) * 0.05f;
						Main.gore[num626].velocity.Y += (float)Main.rand.Next(-10, 11) * 0.05f;
					}
				}
				for (int num627 = 0; num627 < 5; num627++)
				{
					int num628 = Dust.NewDust(npc.position, npc.width, npc.height, 31, 0f, 0f, 100, default(Color), 1.5f);
					Main.dust[num628].velocity = Main.dust[num628].velocity * Main.rand.NextFloat();
				}
				npc.position -= npc.netOffset;
				handled = true;
				return;
			}
		}
	}

	static partial void ServiceStyle39(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style39ServiceKnockback:
				npc.knockBackResist = npc.GetKnockbackMultiplier_ScaledByDifficulty(c.Floats[0]);
				handled = true;
				return;
			case Style39ServiceDamage:
				npc.damage = npc.GetAttackDamage_LerpBetweenFinalValues(c.Floats[0], c.Floats[1]);
				handled = true;
				return;
		}
	}
}
