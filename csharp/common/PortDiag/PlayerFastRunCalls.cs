using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.GameContent;
using Terraria.Graphics.Shaders;

namespace Terraria.PortDiag;

// Step 1d part 8 (plans/63): SpawnFastRunParticles (pristine Player.cs 20349) split in two.
// CALL 144 (synchronous, the update's state): the step sound and its runSoundDelay write, in pristine order. The sound
// decides runSoundDelay, so it stays with the write.
// CALL 864 (presentation, deferred): the dust of the running player, pristine body minus the sound block. The Player
// members are read on the player p at playback, as for the other deferred effects.
internal static class FastRunCall
{
	internal const int StepSound = 144, FastRunDust = 864;
}

internal static unsafe partial class PlayerBridge
{
	/// CALL 144: pristine lines 20352-20356, the step sound when the cooldown is over and the player stands on the ground.
	private static void FastRunStep(Player p)
	{
		if (p.runSoundDelay == 0 && p.velocity.Y == 0f)
		{
			SoundEngine.PlaySound(p.hermesStepSound.SoundType, (int)p.position.X, (int)p.position.Y, p.hermesStepSound.SoundStyle);
			p.runSoundDelay = p.hermesStepSound.IntendedCooldown;
		}
	}

	/// CALL 864: pristine lines 20357-20443 (the dust by the running gear), with the player read at playback.
	private static void FastRunDust(Player p)
	{
		int num = 0;
		if (p.gravDir == -1f)
		{
			num -= p.height;
		}
		if (p.wings == 3 || p.vanityRocketBoots == 6)
		{
			int num2 = Dust.NewDust(new Vector2(p.position.X - 4f, p.position.Y + (float)p.height + (float)num), p.width + 8, 4, 186, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, 50, default, 1.5f);
			Main.dust[num2].velocity *= 0.025f;
			Main.dust[num2].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
			num2 = Dust.NewDust(new Vector2(p.position.X - 4f, p.position.Y + (float)p.height + (float)num), p.width + 8, 4, 186, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, 50, default, 1.5f);
			Main.dust[num2].velocity *= 0.2f;
			Main.dust[num2].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
		else if (p.sailDash)
		{
			for (int i = 0; i < 4; i++)
			{
				int num3 = Dust.NewDust(new Vector2(p.position.X - 4f, p.position.Y), p.width + 8, p.height, 253, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, 100, default, 1.5f);
				Main.dust[num3].noGravity = true;
				Main.dust[num3].velocity.X = Main.dust[num3].velocity.X * 0.2f;
				Main.dust[num3].velocity.Y = Main.dust[num3].velocity.Y * 0.2f;
				Main.dust[num3].shader = GameShaders.Armor.GetSecondaryShader(p.cShoe, p);
				Main.dust[num3].scale += (float)Main.rand.Next(-5, 3) * 0.1f;
				Vector2 vector = new Vector2(Main.rand.Next(-100, 101), Main.rand.Next(-100, 101));
				vector.Normalize();
				vector *= (float)Main.rand.Next(81) * 0.1f;
			}
		}
		else if (p.desertDash)
		{
			Dust dust = Dust.NewDustDirect(new Vector2(p.position.X - 4f, p.position.Y + (float)p.height + (float)num), p.width + 8, 4, 32, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f);
			dust.velocity *= 0.2f;
			dust.velocity.Y -= p.gravDir * 2f;
			dust.shader = GameShaders.Armor.GetSecondaryShader(p.cShoe, p);
		}
		else if (p.coldDash)
		{
			for (int j = 0; j < 2; j++)
			{
				int num4 = ((j != 0) ? Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2), p.position.Y + (float)p.height + p.gfxOffY), p.width / 2, 6, 76, 0f, 0f, 0, default, 1.35f) : Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)p.height + p.gfxOffY), p.width / 2, 6, 76, 0f, 0f, 0, default, 1.35f));
				Main.dust[num4].scale *= 1f + (float)Main.rand.Next(20, 40) * 0.01f;
				Main.dust[num4].noGravity = true;
				Main.dust[num4].noLight = true;
				Main.dust[num4].velocity *= 0.001f;
				Main.dust[num4].velocity.Y -= 0.003f;
				Main.dust[num4].shader = GameShaders.Armor.GetSecondaryShader(p.cShoe, p);
			}
		}
		else if (p.fairyBoots)
		{
			int type = Main.rand.NextFromList(new short[6] { 61, 61, 61, 242, 64, 63 });
			int alpha = 0;
			for (int k = 1; k < 3; k++)
			{
				float scale = 1.5f;
				if (k == 2)
				{
					scale = 1f;
				}
				int num5 = Dust.NewDust(new Vector2(p.position.X - 4f, p.position.Y + (float)p.height + (float)num), p.width + 8, 4, type, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, alpha, default, scale);
				Main.dust[num5].velocity *= 1.5f;
				if (k == 2)
				{
					Main.dust[num5].position += Main.dust[num5].velocity;
				}
				Main.dust[num5].noGravity = true;
				Main.dust[num5].noLightEmittance = true;
				Main.dust[num5].shader = GameShaders.Armor.GetSecondaryShader(p.cShoe, p);
			}
		}
		else if (p.hellfireTreads)
		{
			int num6 = Dust.NewDust(new Vector2(p.position.X - 4f, p.position.Y + (float)p.height + (float)num), p.width + 8, 4, 6, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, 50, default, 2f);
			Main.dust[num6].velocity.X = Main.dust[num6].velocity.X * 0.2f;
			Main.dust[num6].velocity.Y = -1.5f - Main.rand.NextFloat() * 0.5f;
			Main.dust[num6].fadeIn = 0.5f;
			Main.dust[num6].noGravity = true;
			Main.dust[num6].shader = GameShaders.Armor.GetSecondaryShader(p.cShoe, p);
		}
		else
		{
			int num7 = Dust.NewDust(new Vector2(p.position.X - 4f, p.position.Y + (float)p.height + (float)num), p.width + 8, 4, 16, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, 50, default, 1.5f);
			Main.dust[num7].velocity.X = Main.dust[num7].velocity.X * 0.2f;
			Main.dust[num7].velocity.Y = Main.dust[num7].velocity.Y * 0.2f;
			Main.dust[num7].shader = GameShaders.Armor.GetSecondaryShader(p.cShoe, p);
		}
	}
}
