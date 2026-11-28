using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 41 (hoppers), the host side of rust/crates/terraria_rs/src/npc/ai_041.rs (ids
// 4100..4199). The bodies are the pristine statements of the `aiStyle == 41` block (NPC.cs 30117).
internal static unsafe partial class NpcBridge
{
	private const int Style41PresentationFuse = 4100, Style41PresentationBlast = 4101, Style41PresentationHitEffect = 4102;

	static partial void PresentationStyle41(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style41PresentationFuse:
			{
				Vector2 vector72 = new Vector2(-6f, -10f);
				vector72.X *= npc.spriteDirection;
				npc.position += npc.netOffset;
				int num643 = Dust.NewDust(npc.Center + vector72 - Vector2.One * 5f, 4, 4, 6);
				Main.dust[num643].scale = 1.5f;
				Main.dust[num643].noGravity = true;
				Main.dust[num643].velocity = Main.dust[num643].velocity * 0.25f + Vector2.Normalize(vector72) * 1f;
				Main.dust[num643].velocity = Main.dust[num643].velocity.RotatedBy(-MathF.PI / 2f * (float)npc.direction);
				npc.position -= npc.netOffset;
				handled = true;
				return;
			}
			case Style41PresentationBlast:
			{
				// `position += netOffset` was applied by the native side before this yield.
				for (int num644 = 0; num644 < 8; num644++)
				{
					Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 31, 0f, 0f, 100, default(Color), 1.5f);
				}
				for (int num646 = 0; num646 < 32; num646++)
				{
					int num647 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 6, 0f, 0f, 100, default(Color), 2.5f);
					Main.dust[num647].noGravity = true;
					Dust dust = Main.dust[num647];
					dust.velocity *= 3f;
					num647 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y), npc.width, npc.height, 6, 0f, 0f, 100, default(Color), 1.5f);
					dust = Main.dust[num647];
					dust.velocity *= 2f;
					Main.dust[num647].noGravity = true;
				}
				for (int num648 = 0; num648 < 2; num648++)
				{
					int num649 = Gore.NewGore(npc.position + new Vector2((float)(npc.width * Main.rand.Next(100)) / 100f, (float)(npc.height * Main.rand.Next(100)) / 100f) - Vector2.One * 10f, default(Vector2), Main.rand.Next(61, 64));
					Gore gore = Main.gore[num649];
					gore.velocity *= 0.3f;
					Main.gore[num649].velocity.X += (float)Main.rand.Next(-10, 11) * 0.05f;
					Main.gore[num649].velocity.Y += (float)Main.rand.Next(-10, 11) * 0.05f;
				}
				if (npc.ai[2] == 9f) SoundEngine.PlaySound(SoundID.Item14, npc.position);
				handled = true;
				return;
			}
			case Style41PresentationHitEffect:
				StyleKitHitEffect(npc, ref c);
				handled = true;
				return;
		}
	}
}
