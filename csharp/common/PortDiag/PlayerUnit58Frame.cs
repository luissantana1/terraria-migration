using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.Graphics.Shaders;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72 10b-8 part 1 (unit 58 `frame`): the host side of rust/crates/terraria_rs/src/player/u58_wing_frame.rs and
// u58_player_frame.rs. Presentation ids 258000..=258999 only. Each case is a dust, sound or light block of pristine
// Player.WingFrame (29722-30826) or Player.PlayerFrame (36104-36997), verbatim, Main.rand draws included; the native side
// has already set every field the block reads (see pres_queue.rs). Locals the block took from the method travel as the
// command's ints.
internal static unsafe partial class PlayerBridge
{
	private static Action<Player, bool, bool> _wingDustChicken, _wingDustHeroic, _wingDustKazzy;

	private static Action<Player, bool, bool> WingDustDelegate(ref Action<Player, bool, bool> cache, string name)
	{
		if (cache != null) return cache;
		MethodInfo m = typeof(Player).GetMethod(name, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic, null, new[] { typeof(bool), typeof(bool) }, null);
		if (m == null) throw new MissingMethodException("Player", name);
		return cache = (Action<Player, bool, bool>)Delegate.CreateDelegate(typeof(Action<Player, bool, bool>), m);
	}

	static partial void PresentationUnit58(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		bool flag = c.Ints[1] != 0;
		switch (c.Ints[0])
		{
			case 258000: // WF_SOUND: SoundEngine.PlaySound(SoundID.Item13 / Item24, position)
				SoundEngine.PlaySound(c.Ints[1] == 13 ? SoundID.Item13 : SoundID.Item24, p.position);
				handled = true;
				break;
			case 258001: WingFrameRocketDust(p, flag, c.Ints[2]); handled = true; break;
			case 258002: WingFrame30Dust(p, flag); handled = true; break;
			case 258003: WingDustDelegate(ref _wingDustChicken, "ChickenBonesWingDust")(p, flag, c.Ints[2] != 0); handled = true; break;
			case 258004: WingDustDelegate(ref _wingDustHeroic, "HeroicisWingDust")(p, flag, c.Ints[2] != 0); handled = true; break;
			case 258005: WingDustDelegate(ref _wingDustKazzy, "KazzymodusWingDust")(p, flag, c.Ints[2] != 0); handled = true; break;
			case 258006: WingFrame45Dust(p); handled = true; break;
			case 258007: WingFrame39Dust(p, c.Ints[1]); handled = true; break;
			case 258008: WingFrame33Dust(p, flag); handled = true; break;
			case 258009: WingFrame38Dust(p, flag); handled = true; break;
			case 258010: WingFrame29Dust(p, flag); handled = true; break;
			case 258011: Lighting.AddLight(p.Bottom, 0.3f, 0.1f, 0.4f); handled = true; break;
			default: PresentationUnit58Player(p, ref c, ref handled); break;
		}
	}

	// Pristine 29738-29769 (wings 4): the rocket dust loop; num is 2, or 4 when hovering up.
	private static void WingFrameRocketDust(Player p, bool flag, int num)
	{
		for (int i = 0; i < num; i++)
		{
			int type = 6;
			float scale = 1.75f;
			int alpha = 100;
			float x = p.position.X + (float)(p.width / 2) + 16f;
			if (p.direction > 0)
			{
				x = p.position.X + (float)(p.width / 2) - 26f;
			}
			float num2 = p.position.Y + (float)p.height - 18f;
			if (i == 1 || i == 3)
			{
				x = p.position.X + (float)(p.width / 2) + 8f;
				if (p.direction > 0)
				{
					x = p.position.X + (float)(p.width / 2) - 20f;
				}
				num2 += 6f;
			}
			if (i > 1)
			{
				num2 += p.velocity.Y;
			}
			int num3 = Dust.NewDust(new Vector2(x, num2), 8, 8, type, 0f, 0f, alpha, default, scale);
			Main.dust[num3].velocity.X *= 0.1f;
			Main.dust[num3].velocity.Y = Main.dust[num3].velocity.Y * 1f + 2f * p.gravDir - p.velocity.Y * 0.3f;
			Main.dust[num3].noGravity = true;
			Main.dust[num3].noLightEmittance = flag;
			Main.dust[num3].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
			if (num == 4)
			{
				Main.dust[num3].velocity.Y += 6f;
			}
		}
	}

	// Pristine 30073-30115 (wings 30): the two sparkle loops.
	private static void WingFrame30Dust(Player p, bool flag)
	{
		for (int j = 0; j < 4; j++)
		{
			if (Main.rand.Next(4) == 0)
			{
				Vector2 vector = (-0.74539816f + MathF.PI / 8f * (float)j + 0.03f * (float)j).ToRotationVector2() * new Vector2(-p.direction * 20, 20f);
				Dust dust = Main.dust[Dust.NewDust(p.Center, 0, 0, 229, 0f, 0f, 100, Color.White, 0.8f)];
				dust.noGravity = true;
				dust.noLightEmittance = flag;
				dust.position = p.Center + vector;
				dust.velocity = p.DirectionTo(dust.position) * 2f;
				if (Main.rand.Next(10) != 0)
				{
					dust.customData = p;
				}
				else
				{
					dust.fadeIn = 0.5f;
				}
				dust.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
			}
		}
		for (int k = 0; k < 4; k++)
		{
			if (Main.rand.Next(8) == 0)
			{
				Vector2 vector2 = (-0.7053982f + MathF.PI / 8f * (float)k + 0.03f * (float)k).ToRotationVector2() * new Vector2(p.direction * 20, 24f) + new Vector2((float)(-p.direction) * 16f, 0f);
				Dust dust2 = Main.dust[Dust.NewDust(p.Center, 0, 0, 229, 0f, 0f, 100, Color.White, 0.5f)];
				dust2.noGravity = true;
				dust2.noLightEmittance = flag;
				dust2.position = p.Center + vector2;
				dust2.velocity = Vector2.Normalize(dust2.position - p.Center - new Vector2((float)(-p.direction) * 16f, 0f)) * 2f;
				dust2.position += dust2.velocity * 5f;
				if (Main.rand.Next(10) != 0)
				{
					dust2.customData = p;
				}
				else
				{
					dust2.fadeIn = 0.5f;
				}
				dust2.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
			}
		}
	}

	// Pristine 30495-30508 (wings 45): the sparkle after the frame logic.
	private static void WingFrame45Dust(Player p)
	{
		if (Main.netMode != 2 && Main.rand.Next(8) == 0)
		{
			Rectangle r = Utils.CenteredRectangle(Main.ReverseGravitySupport(p.Bottom - Main.screenPosition) + Main.screenPosition, new Vector2(40f, 24f));
			Dust dust3 = Dust.NewDustDirect(r.TopLeft(), r.Width, r.Height, 43, 0f, 0f, 0, Color.White * 0.5f, 0.2f);
			dust3.fadeIn = 0.4f;
			dust3.velocity += p.velocity;
			dust3.velocity *= 0.35f;
			dust3.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
	}

	// Pristine 30597-30608 (wings 39): num31 black dust specks (the count was decided from the new wingFrame).
	private static void WingFrame39Dust(Player p, int num31)
	{
		Rectangle r2 = Utils.CenteredRectangle((p.gravDir == 1f) ? (p.Bottom + new Vector2(0f, -10f)) : (p.Top + new Vector2(0f, 10f)), new Vector2(50f, 20f));
		for (int l = 0; l < num31; l++)
		{
			Dust dust4 = Dust.NewDustDirect(r2.TopLeft(), r2.Width, r2.Height, 31, 0f, 0f, 0, Color.Black);
			dust4.scale = 0.7f;
			dust4.velocity *= 0.4f;
			dust4.velocity.Y += p.gravDir * 0.5f;
			dust4.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
	}

	// Pristine 30623-30656 (wings 33).
	private static void WingFrame33Dust(Player p, bool flag)
	{
		Color newColor = Main.hslToRgb(Main.rgbToHsl(p.eyeColor).X, 1f, 0.5f);
		int num32 = ((p.direction != 1) ? (-4) : 0);
		int num33 = ((p.gravDir == 1f) ? p.height : 0);
		for (int m = 0; m < 2; m++)
		{
			Dust dust5 = Main.dust[Dust.NewDust(p.position, p.width, p.height, 182, p.velocity.X, p.velocity.Y, 127, newColor)];
			dust5.noGravity = true;
			dust5.fadeIn = 1f;
			dust5.scale = 1f;
			dust5.noLight = true;
			dust5.noLightEmittance = flag;
			dust5.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
			switch (m)
			{
			case 0:
				dust5.position = new Vector2(p.position.X + (float)num32, p.position.Y + (float)num33);
				dust5.velocity.X = dust5.velocity.X * 1f - 2f - p.velocity.X * 0.3f;
				dust5.velocity.Y = dust5.velocity.Y * 1f + 2f * p.gravDir - p.velocity.Y * 0.3f;
				break;
			case 1:
				dust5.position = new Vector2(p.position.X + (float)p.width + (float)num32, p.position.Y + (float)num33);
				dust5.velocity.X = dust5.velocity.X * 1f + 2f - p.velocity.X * 0.3f;
				dust5.velocity.Y = dust5.velocity.Y * 1f + 2f * p.gravDir - p.velocity.Y * 0.3f;
				break;
			}
			if (dust5.dustIndex != 6000)
			{
				Dust dust6 = Dust.CloneDust(dust5);
				dust6.scale *= 0.65f;
				dust6.fadeIn *= 0.65f;
				dust6.color = new Color(255, 255, 255, 255);
				dust5.noLight = true;
				dust5.noLightEmittance = flag;
				dust5.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
			}
		}
	}

	// Pristine 30703-30747 (wings 38).
	private static void WingFrame38Dust(Player p, bool flag)
	{
		Vector2 vector3 = new Vector2(p.direction, p.gravDir);
		Vector2 value = p.velocity * 0.5f;
		int type2 = 267;
		int num34 = p.miscCounter * p.direction;
		for (int n = 0; n < 3; n++)
		{
			Vector2 vector4 = Vector2.Zero;
			switch (n)
			{
			case 1:
				vector4 = p.velocity * -0.33f;
				break;
			case 2:
				vector4 = p.velocity * -0.66f;
				break;
			}
			Vector2 vector5 = new Vector2(-39f, 6f) * vector3 + new Vector2(2f, 0f).RotatedBy((float)num34 / -15f * (MathF.PI * 2f));
			Dust dust7 = Dust.NewDustPerfect(p.Center + vector5 + vector4, type2, value, 0, p.underShirtColor);
			dust7.noGravity = true;
			dust7.noLight = true;
			dust7.noLightEmittance = flag;
			dust7.scale = 0.47f;
			dust7.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
			vector5 = new Vector2(-23f, 2f) * vector3 + new Vector2(2f, 0f).RotatedBy((float)num34 / -15f * (MathF.PI * 2f));
			Dust dust8 = Dust.NewDustPerfect(p.Center + vector5 + vector4, type2, value, 0, p.underShirtColor);
			dust8.noGravity = true;
			dust8.noLight = true;
			dust8.noLightEmittance = flag;
			dust8.scale = 0.35f;
			dust8.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
			vector5 = new Vector2(-31f, -6f) * vector3 + new Vector2(2f, 0f).RotatedBy((float)num34 / -20f * (MathF.PI * 2f));
			Dust dust9 = Dust.NewDustPerfect(p.Center + vector5 + vector4, type2, value, 0, p.underShirtColor);
			dust9.noGravity = true;
			dust9.noLight = true;
			dust9.noLightEmittance = flag;
			dust9.scale = 0.49f;
			dust9.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
	}

	// Pristine 30800-30818 (wings 29, in the falling branch): the guard draw and the fire dust.
	private static void WingFrame29Dust(Player p, bool flag)
	{
		if (Main.rand.Next(5) == 0)
		{
			int num40 = 4;
			if (p.direction == 1)
			{
				num40 = -40;
			}
			int num41 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num40, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 6, 0f, 0f, 100, default, 2.4f);
			Main.dust[num41].noGravity = true;
			Main.dust[num41].noLightEmittance = flag;
			Main.dust[num41].velocity *= 0.3f;
			if (Main.rand.Next(10) == 0)
			{
				Main.dust[num41].fadeIn = 2f;
			}
			Main.dust[num41].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
	}
}
