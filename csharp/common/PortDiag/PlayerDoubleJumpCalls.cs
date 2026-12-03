using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.GameContent;
using Terraria.Graphics.Shaders;
using Terraria.ID;

namespace Terraria.PortDiag;

// Step 1d part 7 (plans/63): DoubleJumpVisuals' dust, gore and sound draws (pristine Player.cs 22070), deferred as CALL 863.
// The branch choice (mask) and sandStorm are native in the update (u3_body_c.rs double_jump_visuals_write). The body below is
// the pristine body with the six branch conditions replaced by the mask, the sandStorm write removed and the gore gate
// read from the mask; the Player members are read on the player p at playback.
internal static class DoubleJumpCall
{
	internal const int DoubleJumpDust = 863;
}

internal static unsafe partial class PlayerBridge
{
	private static void ExecuteDoubleJumpDust(Player p, ref NativeNpcCommand c)
	{
		DoubleJumpVisualsDust(p, c.Ints[1], c.Ints[2]);
		InvalidateContext();
	}

	private static void DoubleJumpVisualsDust(Player p, int mask, int jump)
	{
		if ((mask & 1) != 0)
		{
			int num = p.height;
			if (p.gravDir == -1f)
			{
				num = -6;
			}
			int num2 = Dust.NewDust(new Vector2(p.position.X - 4f, p.position.Y + (float)num), p.width + 8, 4, 16, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, 100, default, 1.5f);
			Main.dust[num2].velocity.X = Main.dust[num2].velocity.X * 0.5f - p.velocity.X * 0.1f;
			Main.dust[num2].velocity.Y = Main.dust[num2].velocity.Y * 0.5f - p.velocity.Y * 0.3f;
		}
		if ((mask & 2) != 0)
		{
			int num3 = p.height;
			if (p.gravDir == -1f)
			{
				num3 = -6;
			}
			float num4 = ((float)jump / 75f + 1f) / 2f;
			for (int i = 0; i < 3; i++)
			{
				int num5 = Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)(num3 / 2)), p.width, 32, 124, p.velocity.X * 0.3f, p.velocity.Y * 0.3f, 150, default, 1f * num4);
				Main.dust[num5].velocity *= 0.5f * num4;
				Main.dust[num5].fadeIn = 1.5f * num4;
			}
			if ((mask & 64) != 0)
			{
				int num6 = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 18f, p.position.Y + (float)(num3 / 2)), new Vector2(0f - p.velocity.X, 0f - p.velocity.Y), Main.rand.Next(220, 223), num4);
				Main.gore[num6].velocity = p.velocity * 0.3f * num4;
				Main.gore[num6].alpha = 100;
			}
		}
		if ((mask & 4) != 0)
		{
			int num7 = p.height;
			if (p.gravDir == -1f)
			{
				num7 = -6;
			}
			int num8 = Dust.NewDust(new Vector2(p.position.X - 4f, p.position.Y + (float)num7), p.width + 8, 4, 188, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, 100, default, 1.5f);
			Main.dust[num8].velocity.X = Main.dust[num8].velocity.X * 0.5f - p.velocity.X * 0.1f;
			Main.dust[num8].velocity.Y = Main.dust[num8].velocity.Y * 0.5f - p.velocity.Y * 0.3f;
			Main.dust[num8].velocity *= 0.5f;
		}
		if ((mask & 8) != 0)
		{
			Dust obj = Main.dust[Dust.NewDust(p.position, p.width, p.height, Utils.SelectRandom<int>(Main.rand, 176, 177, 179))];
			obj.velocity = Vector2.Zero;
			obj.noGravity = true;
			obj.scale = 0.5f + Main.rand.NextFloat() * 0.8f;
			obj.fadeIn = 1f + Main.rand.NextFloat() * 2f;
			obj.shader = GameShaders.Armor.GetSecondaryShader(p.cMount, p);
		}
		if ((mask & 16) != 0)
		{
			int num9 = 1;
			if (jump > 0)
			{
				num9 = 2;
			}
			int num10 = p.height - 6;
			if (p.gravDir == -1f)
			{
				num10 = 6;
			}
			for (int j = 0; j < num9; j++)
			{
				int num11 = Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)num10), p.width, 12, 253, p.velocity.X * 0.3f, p.velocity.Y * 0.3f, 100, default, 1.5f);
				Main.dust[num11].scale += (float)Main.rand.Next(-5, 3) * 0.1f;
				if (jump <= 0)
				{
					Main.dust[num11].scale *= 0.8f;
				}
				else
				{
					Main.dust[num11].velocity -= p.velocity / 5f;
				}
				Main.dust[num11].noGravity = true;
				Vector2 vector = new Vector2(Main.rand.Next(-100, 101), Main.rand.Next(-100, 101));
				vector.Normalize();
				vector *= (float)Main.rand.Next(81) * 0.1f;
			}
		}
		if ((mask & 32) == 0)
		{
			return;
		}
		int num12 = p.height - 6;
		if (p.gravDir == -1f)
		{
			num12 = 6;
		}
		for (int k = 0; k < 2; k++)
		{
			int num13 = Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)num12), p.width, 12, 76, p.velocity.X * 0.3f, p.velocity.Y * 0.3f);
			Main.dust[num13].velocity *= 0.1f;
			if (k == 0)
			{
				Main.dust[num13].velocity += p.velocity * 0.03f;
			}
			else
			{
				Main.dust[num13].velocity -= p.velocity * 0.03f;
			}
			Main.dust[num13].velocity -= p.velocity * 0.1f;
			Main.dust[num13].noGravity = true;
			Main.dust[num13].noLight = true;
		}
		for (int l = 0; l < 3; l++)
		{
			int num14 = Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)num12), p.width, 12, 76, p.velocity.X * 0.3f, p.velocity.Y * 0.3f);
			Main.dust[num14].fadeIn = 1.5f;
			Main.dust[num14].velocity *= 0.6f;
			Main.dust[num14].velocity += p.velocity * 0.8f;
			Main.dust[num14].noGravity = true;
			Main.dust[num14].noLight = true;
		}
		for (int m = 0; m < 3; m++)
		{
			int num15 = Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)num12), p.width, 12, 76, p.velocity.X * 0.3f, p.velocity.Y * 0.3f);
			Main.dust[num15].fadeIn = 1.5f;
			Main.dust[num15].velocity *= 0.6f;
			Main.dust[num15].velocity -= p.velocity * 0.8f;
			Main.dust[num15].noGravity = true;
			Main.dust[num15].noLight = true;
		}
	}
}
