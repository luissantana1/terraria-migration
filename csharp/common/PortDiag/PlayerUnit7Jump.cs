using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.Graphics.CameraModifiers;
using Terraria.Graphics.Shaders;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 32 unit 7 `jump` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u7_jump.rs. Presentation and service ids 207000..=207999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
// Services: 207000 stomp check (Ints[1] = npc), 207001 Main.npc[Ints[1]].immune[whoAmI] = Ints[2], 207002 stool jump.
// Presentations 207100..=207108: the double-jump sound plus dust/gore of JumpMovement (pristine Player.cs 20959-21197,
// verbatim, Main.rand draws included); 207109 the mount-43 jump sound. The native side has already set the flags,
// velocity and jump the visuals read.
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit7(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 207100: Unit7JumpVisualSimple(p); handled = true; break; // sandstorm
			case 207101: Unit7JumpVisualSimple(p); handled = true; break; // blizzard
			case 207102: Unit7JumpVisualSail(p); handled = true; break;
			case 207103: Unit7JumpVisualFart(p); handled = true; break;
			case 207104: Unit7JumpVisualRing(p, 0); handled = true; break; // unicorn
			case 207105: Unit7JumpVisualRing(p, 6); handled = true; break; // wall of flesh goat
			case 207106: Unit7JumpVisualRing(p, 31); handled = true; break; // basilisk
			case 207107: Unit7JumpVisualSantank(p); handled = true; break;
			case 207108: Unit7JumpVisualCloud(p); handled = true; break;
			case 207109: SoundEngine.PlaySound(SoundID.Item168, p.Center); handled = true; break;
		}
	}

	static partial void ServiceUnit7(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 207000:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.maxNPCs || Main.npc[i] == null || p.whoAmI < 0 || p.whoAmI >= Main.npc[i].immune.Length) return;
				NPC n = Main.npc[i];
				bool ok = n.active && !n.dontTakeDamage && !n.friendly && n.immune[p.whoAmI] == 0 && p.CanNPCBeHitByPlayerOrPlayerProjectile(n);
				result->BoolValue = (byte)(ok ? 1 : 0);
				result->IntValue = n.noTileCollide ? 1 : 0;
				handled = true;
				break;
			}
			case 207001:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.maxNPCs || Main.npc[i] == null || p.whoAmI < 0 || p.whoAmI >= Main.npc[i].immune.Length) return;
				Main.npc[i].immune[p.whoAmI] = c.Ints[2];
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				break;
			}
			case 207002:
				p.portableStoolInfo.IsInUse = false;
				if (Main.myPlayer == p.whoAmI)
				{
					FixedMovePerFrameCameraModifier modifier = new FixedMovePerFrameCameraModifier(p.Center, new Vector2(0f, p.portableStoolInfo.HeightBoost), 0f, 2f, "StoolJump");
					Main.instance.CameraModifiers.Add(modifier);
				}
				handled = true;
				break;
		}
	}

	// Sandstorm / blizzard: only the sound.
	private static void Unit7JumpVisualSimple(Player p)
	{
		SoundEngine.PlaySound(16, (int)p.position.X, (int)p.position.Y);
	}

	private static void Unit7JumpVisualSail(Player p)
	{
		int num7 = p.height;
		if (p.gravDir == -1f)
		{
			num7 = 0;
		}
		SoundEngine.PlaySound(16, (int)p.position.X, (int)p.position.Y);
		for (int l = 0; l < 30; l++)
		{
			int num8 = Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)num7), p.width, 12, 253, p.velocity.X * 0.3f, p.velocity.Y * 0.3f, 100, default(Color), 1.5f);
			if (l % 2 == 0)
			{
				Main.dust[num8].velocity.X += (float)Main.rand.Next(30, 71) * 0.1f;
			}
			else
			{
				Main.dust[num8].velocity.X -= (float)Main.rand.Next(30, 71) * 0.1f;
			}
			Main.dust[num8].velocity.Y += (float)Main.rand.Next(-10, 31) * 0.1f;
			Main.dust[num8].noGravity = true;
			Main.dust[num8].scale += (float)Main.rand.Next(-10, 41) * 0.01f;
			Main.dust[num8].velocity *= Main.dust[num8].scale * 0.7f;
			Vector2 vector = new Vector2(Main.rand.Next(-100, 101), Main.rand.Next(-100, 101));
			vector.Normalize();
			vector *= (float)Main.rand.Next(81) * 0.1f;
		}
	}

	private static void Unit7JumpVisualFart(Player p)
	{
		int num9 = p.height;
		if (p.gravDir == -1f)
		{
			num9 = 0;
		}
		SoundEngine.PlaySound(SoundID.Item16, p.position);
		for (int m = 0; m < 10; m++)
		{
			int num10 = Dust.NewDust(new Vector2(p.position.X - 34f, p.position.Y + (float)num9 - 16f), 102, 32, 188, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, 100, default(Color), 1.5f);
			Main.dust[num10].velocity.X = Main.dust[num10].velocity.X * 0.5f - p.velocity.X * 0.1f;
			Main.dust[num10].velocity.Y = Main.dust[num10].velocity.Y * 0.5f - p.velocity.Y * 0.3f;
		}
		int num11 = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 16f, p.position.Y + (float)num9 - 16f), new Vector2(0f - p.velocity.X, 0f - p.velocity.Y), Main.rand.Next(435, 438));
		Main.gore[num11].velocity.X = Main.gore[num11].velocity.X * 0.1f - p.velocity.X * 0.1f;
		Main.gore[num11].velocity.Y = Main.gore[num11].velocity.Y * 0.1f - p.velocity.Y * 0.05f;
		num11 = Gore.NewGore(new Vector2(p.position.X - 36f, p.position.Y + (float)num9 - 16f), new Vector2(0f - p.velocity.X, 0f - p.velocity.Y), Main.rand.Next(435, 438));
		Main.gore[num11].velocity.X = Main.gore[num11].velocity.X * 0.1f - p.velocity.X * 0.1f;
		Main.gore[num11].velocity.Y = Main.gore[num11].velocity.Y * 0.1f - p.velocity.Y * 0.05f;
		num11 = Gore.NewGore(new Vector2(p.position.X + (float)p.width + 4f, p.position.Y + (float)num9 - 16f), new Vector2(0f - p.velocity.X, 0f - p.velocity.Y), Main.rand.Next(435, 438));
		Main.gore[num11].velocity.X = Main.gore[num11].velocity.X * 0.1f - p.velocity.X * 0.1f;
		Main.gore[num11].velocity.Y = Main.gore[num11].velocity.Y * 0.1f - p.velocity.Y * 0.05f;
	}

	// Unicorn (dustType 0: Utils.SelectRandom(176, 177, 179) per dust), wall of flesh goat (6), basilisk (31).
	private static void Unit7JumpVisualRing(Player p, int dustType)
	{
		SoundEngine.PlaySound(16, (int)p.position.X, (int)p.position.Y);
		Vector2 center = p.Center;
		Vector2 vector2 = new Vector2(50f, 20f);
		float num12 = MathF.PI * 2f * Main.rand.NextFloat();
		for (int n = 0; n < 5; n++)
		{
			for (float num13 = 0f; num13 < 14f; num13++)
			{
				int type = dustType == 0 ? Utils.SelectRandom<int>(Main.rand, 176, 177, 179) : dustType;
				Dust obj = Main.dust[Dust.NewDust(center, 0, 0, type)];
				Vector2 vector3 = Vector2.UnitY.RotatedBy(num13 * (MathF.PI * 2f) / 14f + num12);
				vector3 *= 0.2f * (float)n;
				obj.position = center + vector3 * vector2;
				obj.velocity = vector3 + new Vector2(0f, p.gravDir * 4f);
				obj.noGravity = true;
				obj.scale = 1f + Main.rand.NextFloat() * 0.8f;
				obj.fadeIn = Main.rand.NextFloat() * 2f;
				obj.shader = GameShaders.Armor.GetSecondaryShader(p.cMount, p);
			}
		}
	}

	private static void Unit7JumpVisualSantank(Player p)
	{
		int num20 = p.height;
		if (p.gravDir == -1f)
		{
			num20 = 0;
		}
		SoundEngine.PlaySound(16, (int)p.position.X, (int)p.position.Y);
		for (int num21 = 0; num21 < 15; num21++)
		{
			int num22 = Dust.NewDust(new Vector2(p.position.X - 34f, p.position.Y + (float)num20 - 16f), 102, 32, 4, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, 100, new Color(250, 230, 230, 150), 1.5f);
			Main.dust[num22].velocity.X = Main.dust[num22].velocity.X * 0.5f - p.velocity.X * 0.1f;
			Main.dust[num22].velocity.Y = Main.dust[num22].velocity.Y * 0.5f - p.velocity.Y * 0.3f;
			Main.dust[num22].noGravity = true;
			num22 = Dust.NewDust(new Vector2(p.position.X - 34f, p.position.Y + (float)num20 - 16f), 102, 32, 6, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, 20, default(Color), 1.5f);
			Main.dust[num22].velocity.Y--;
			if (num21 % 2 == 0)
			{
				Main.dust[num22].fadeIn = Main.rand.NextFloat() * 2f;
			}
		}
		float y = p.Bottom.Y - 22f;
		for (int num23 = 0; num23 < 3; num23++)
		{
			Vector2 vector8 = p.Center;
			switch (num23)
			{
			case 0:
				vector8 = new Vector2(p.Center.X - 16f, y);
				break;
			case 1:
				vector8 = new Vector2(p.position.X - 36f, y);
				break;
			case 2:
				vector8 = new Vector2(p.Right.X + 4f, y);
				break;
			}
			int num24 = Gore.NewGore(vector8, new Vector2(0f - p.velocity.X, 0f - p.velocity.Y), Main.rand.Next(61, 63));
			Main.gore[num24].velocity *= 0.1f;
			Main.gore[num24].velocity.X -= p.velocity.X * 0.1f;
			Main.gore[num24].velocity.Y -= p.velocity.Y * 0.05f;
			Main.gore[num24].velocity += Main.rand.NextVector2Circular(1f, 1f) * 0.5f;
		}
	}

	private static void Unit7JumpVisualCloud(Player p)
	{
		int num25 = p.height;
		if (p.gravDir == -1f)
		{
			num25 = 0;
		}
		SoundEngine.PlaySound(16, (int)p.position.X, (int)p.position.Y);
		for (int num26 = 0; num26 < 10; num26++)
		{
			int num27 = Dust.NewDust(new Vector2(p.position.X - 34f, p.position.Y + (float)num25 - 16f), 102, 32, 16, (0f - p.velocity.X) * 0.5f, p.velocity.Y * 0.5f, 100, default(Color), 1.5f);
			Main.dust[num27].velocity.X = Main.dust[num27].velocity.X * 0.5f - p.velocity.X * 0.1f;
			Main.dust[num27].velocity.Y = Main.dust[num27].velocity.Y * 0.5f - p.velocity.Y * 0.3f;
		}
		int num28 = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 16f, p.position.Y + (float)num25 - 16f), new Vector2(0f - p.velocity.X, 0f - p.velocity.Y), Main.rand.Next(11, 14));
		Main.gore[num28].velocity.X = Main.gore[num28].velocity.X * 0.1f - p.velocity.X * 0.1f;
		Main.gore[num28].velocity.Y = Main.gore[num28].velocity.Y * 0.1f - p.velocity.Y * 0.05f;
		num28 = Gore.NewGore(new Vector2(p.position.X - 36f, p.position.Y + (float)num25 - 16f), new Vector2(0f - p.velocity.X, 0f - p.velocity.Y), Main.rand.Next(11, 14));
		Main.gore[num28].velocity.X = Main.gore[num28].velocity.X * 0.1f - p.velocity.X * 0.1f;
		Main.gore[num28].velocity.Y = Main.gore[num28].velocity.Y * 0.1f - p.velocity.Y * 0.05f;
		num28 = Gore.NewGore(new Vector2(p.position.X + (float)p.width + 4f, p.position.Y + (float)num25 - 16f), new Vector2(0f - p.velocity.X, 0f - p.velocity.Y), Main.rand.Next(11, 14));
		Main.gore[num28].velocity.X = Main.gore[num28].velocity.X * 0.1f - p.velocity.X * 0.1f;
		Main.gore[num28].velocity.Y = Main.gore[num28].velocity.Y * 0.1f - p.velocity.Y * 0.05f;
	}
}
