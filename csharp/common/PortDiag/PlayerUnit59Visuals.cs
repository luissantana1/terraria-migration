using System;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Drawing;
using Terraria.Graphics.Shaders;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Plan 72 10b-8 part 3 (unit 59 `visuals`): the host side of rust/crates/terraria_rs/src/player/u59_visuals.rs. Presentation ids
// 259000..=259007. Each case runs one presentation method of Player verbatim (Main.rand draws included); the native side has
// made the method's early-outs, so a case may still test conditions that need managed state (the team hair dye id).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit59(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 259000: PvRocketBootVisuals(p); handled = true; break;
			case 259001: PvWingAirVisuals(p); handled = true; break;
			case 259002: PvUpdateArmorLights(p); handled = true; break;
			case 259003: PvYoraiz0rEye(p); handled = true; break;
			case 259004: PvUpdateHairDyeDust(p); handled = true; break;
			case 259005: PvUpdateParticles(p); handled = true; break;
			case 259006: PvUpdateAdvancedShadows(p); handled = true; break;
			case 259007: PvDoDeadCellsBeheadedParticles(p); handled = true; break;
		}
	}

	// Pristine Player.RocketBootVisuals, verbatim (this -> p).
	private static void PvRocketBootVisuals(Player p)
	{
		if (p.vanityRocketBoots == 0)
		{
			return;
		}
		int num = p.height;
		if (p.gravDir == -1f)
		{
			num = 4;
		}
		for (int i = 0; i < 2; i++)
		{
			int num2 = ((i == 0) ? 2 : (-2));
			Vector2 vector = p.position + p.netOffset;
			Rectangle r = ((i != 0) ? new Rectangle((int)vector.X + p.width - 4, (int)vector.Y + num - 10, 8, 8) : new Rectangle((int)vector.X - 4, (int)vector.Y + num - 10, 8, 8));
			if (p.direction == -1)
			{
				r.X -= 4;
			}
			int type = 6;
			float scale = 2.5f;
			int alpha = 100;
			float num3 = 1f;
			Vector2 vector2 = new Vector2((float)(-num2) - p.velocity.X * 0.3f, 2f * p.gravDir - p.velocity.Y * 0.3f);
			Dust dust;
			switch (p.vanityRocketBoots)
			{
			case 5:
				type = 6;
				scale = 2.5f;
				break;
			case 1:
				if (p.socialShadowRocketBoots)
				{
					type = 27;
					scale = 1.5f;
				}
				break;
			case 3:
				type = 76;
				scale = 1f;
				alpha = 20;
				break;
			case 6:
				type = 186;
				scale = 1.5f;
				alpha = 20;
				break;
			case 2:
				if (p.fairyBoots)
				{
					type = Main.rand.NextFromList(new short[6] { 61, 61, 61, 242, 64, 63 });
					scale = 2f;
					alpha = 120;
				}
				else
				{
					type = 16;
					scale = 1.5f;
					alpha = 20;
				}
				break;
			case 4:
			{
				int num4 = Main.rand.Next(6);
				if (p.cShoe > 0)
				{
					num4 = 2;
				}
				r.Y += 2 * (int)p.gravDir;
				if (num4 == 0 || num4 == 1)
				{
					dust = Dust.NewDustDirect(r.TopLeft(), r.Width, r.Height, 278, 0f, 0f, 100, Color.Lerp(Color.LimeGreen, Color.White, Main.rand.NextFloat() * 0.3f));
					dust.shader = GameShaders.Armor.GetSecondaryShader(p.cShoe, p);
					dust.scale = 0.66f;
					dust.noGravity = true;
					dust.velocity *= 0.25f;
					dust.velocity -= p.velocity * 0.5f;
					dust.velocity += vector2 * 0.5f;
					dust.position += dust.velocity * 4f;
					if (Main.rand.Next(5) == 0)
					{
						dust.fadeIn = 0.8f;
					}
					continue;
				}
				type = 107;
				alpha = 100;
				scale = 0.7f;
				num3 = 0.5f;
				break;
			}
			}
			dust = Dust.NewDustDirect(r.TopLeft(), r.Width, r.Height, type, 0f, 0f, alpha, default, scale);
			dust.shader = GameShaders.Armor.GetSecondaryShader(p.cShoe, p);
			dust.velocity += vector2;
			dust.velocity *= num3;
			switch (p.vanityRocketBoots)
			{
			case 5:
				dust.noGravity = true;
				break;
			case 1:
				dust.noGravity = true;
				break;
			case 2:
				dust.velocity *= 0.1f;
				break;
			case 6:
				dust.velocity *= 0.1f;
				break;
			case 3:
				dust.velocity *= 0.05f;
				dust.velocity.Y += 0.15f;
				dust.noLight = true;
				if (Main.rand.Next(2) == 0)
				{
					dust.noGravity = true;
					dust.scale = 1.75f;
				}
				break;
			}
			if (p.fairyBoots)
			{
				dust.noGravity = true;
				dust.noLightEmittance = true;
			}
		}
	}

	// Pristine Player.WingAirVisuals, verbatim (this -> p).
	private static void PvWingAirVisuals(Player p)
	{
		bool noLightEmittance = p.wingsLogic != p.wings;
		if (p.wings == 10 && Main.rand.Next(2) == 0)
		{
			int num = 4;
			if (p.direction == 1)
			{
				num = -40;
			}
			int num2 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 76, 0f, 0f, 50, default, 0.6f);
			Main.dust[num2].fadeIn = 1.1f;
			Main.dust[num2].noGravity = true;
			Main.dust[num2].noLight = true;
			Main.dust[num2].velocity *= 0.3f;
			Main.dust[num2].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
		if (p.wings == 34 && Main.rand.Next(2) == 0)
		{
			int num3 = 4;
			if (p.direction == 1)
			{
				num3 = -40;
			}
			int num4 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num3, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 261, 0f, 0f, 50, default, 0.6f);
			Main.dust[num4].fadeIn = 1.1f;
			Main.dust[num4].noGravity = true;
			Main.dust[num4].noLight = true;
			Main.dust[num4].noLightEmittance = noLightEmittance;
			Main.dust[num4].velocity *= 0.3f;
			Main.dust[num4].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
		if (p.wings == 51 && Main.rand.Next(2) == 0)
		{
			int num5 = 4;
			if (p.direction == 1)
			{
				num5 = -40;
			}
			int num6 = Dust.NewDust(newColor: new Color(230, 130, 55), Position: new Vector2(p.position.X + (float)(p.width / 2) + (float)num5, p.position.Y + (float)(p.height / 2) - 15f), Width: 30, Height: 30, Type: 261, SpeedX: 0f, SpeedY: 0f, Alpha: 50, Scale: 0.6f);
			Main.dust[num6].fadeIn = 1.1f;
			Main.dust[num6].noGravity = true;
			Main.dust[num6].noLight = true;
			Main.dust[num6].noLightEmittance = noLightEmittance;
			Main.dust[num6].velocity *= 0.3f;
			Main.dust[num6].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
		_ = p.wings;
		_ = 47;
		_ = p.wings;
		_ = 50;
		_ = p.wings;
		_ = 40;
		_ = p.wings;
		_ = 44;
		if (p.wings == 9 && Main.rand.Next(2) == 0)
		{
			int num7 = 4;
			if (p.direction == 1)
			{
				num7 = -40;
			}
			int num8 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num7, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 6, 0f, 0f, 200, default, 2f);
			Main.dust[num8].noGravity = true;
			Main.dust[num8].noLightEmittance = noLightEmittance;
			Main.dust[num8].velocity *= 0.3f;
			Main.dust[num8].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
		if (p.wings == 6 && Main.rand.Next(4) == 0)
		{
			int num9 = 4;
			if (p.direction == 1)
			{
				num9 = -40;
			}
			int num10 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num9, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 55, 0f, 0f, 200);
			Main.dust[num10].velocity *= 0.3f;
			Main.dust[num10].noLightEmittance = noLightEmittance;
			Main.dust[num10].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
		if (p.wings == 5 && Main.rand.Next(3) == 0)
		{
			int num11 = 6;
			if (p.direction == 1)
			{
				num11 = -30;
			}
			int num12 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num11, p.position.Y), 18, p.height, 58, 0f, 0f, 255, default, 1.2f);
			Main.dust[num12].noLightEmittance = noLightEmittance;
			Main.dust[num12].velocity *= 0.3f;
			Main.dust[num12].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
		if (p.wings == 26)
		{
			int num13 = 6;
			if (p.direction == 1)
			{
				num13 = -30;
			}
			int num14 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num13, p.position.Y), 18, p.height, 217, 0f, 0f, 100, default, 1.4f);
			Main.dust[num14].noGravity = true;
			Main.dust[num14].noLight = true;
			Main.dust[num14].velocity /= 4f;
			Main.dust[num14].velocity -= p.velocity;
			Main.dust[num14].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
			if (Main.rand.Next(2) == 0)
			{
				num13 = -24;
				if (p.direction == 1)
				{
					num13 = 12;
				}
				float num15 = p.position.Y;
				if (p.gravDir == -1f)
				{
					num15 += (float)(p.height / 2);
				}
				num14 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num13, num15), 12, p.height / 2, 217, 0f, 0f, 100, default, 1.4f);
				Main.dust[num14].noGravity = true;
				Main.dust[num14].noLight = true;
				Main.dust[num14].velocity /= 4f;
				Main.dust[num14].velocity -= p.velocity;
				Main.dust[num14].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
			}
		}
		if (p.wings == 37)
		{
			int num16 = 6;
			if (p.direction == 1)
			{
				num16 = -30;
			}
			Dust dust = Dust.NewDustDirect(new Vector2(p.position.X + (float)(p.width / 2) + (float)num16, p.position.Y), 24, p.height, Utils.SelectRandom<int>(Main.rand, 31, 31, 31), 0f, 0f, 100);
			dust.noGravity = true;
			dust.noLight = true;
			dust.velocity /= 4f;
			dust.velocity -= p.velocity / 2f;
			dust.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
			if (dust.type == 55)
			{
				dust.noGravity = true;
				dust.velocity *= 2f;
				dust.color = Color.Red;
			}
			if (Main.rand.Next(3) == 0)
			{
				num16 = -24;
				if (p.direction == 1)
				{
					num16 = 12;
				}
				float num17 = p.position.Y;
				if (p.gravDir == -1f)
				{
					num17 += (float)(p.height / 2);
				}
				dust = Dust.NewDustDirect(new Vector2(p.position.X + (float)(p.width / 2) + (float)num16, num17), 16, p.height / 2, Utils.SelectRandom<int>(Main.rand, 31, 31, 31), 0f, 0f, 100);
				dust.noGravity = true;
				dust.noLight = true;
				dust.velocity /= 4f;
				dust.velocity -= p.velocity / 2f;
				dust.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				if (dust.type == 55)
				{
					dust.noGravity = true;
					dust.velocity *= 2f;
					dust.color = Color.Red;
				}
			}
		}
		if (p.wings == 29 && Main.rand.Next(3) == 0)
		{
			int num18 = 4;
			if (p.direction == 1)
			{
				num18 = -40;
			}
			int num19 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num18, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 6, 0f, 0f, 100, default, 2.4f);
			Main.dust[num19].noGravity = true;
			Main.dust[num19].velocity *= 0.3f;
			Main.dust[num19].noLightEmittance = noLightEmittance;
			if (Main.rand.Next(10) == 0)
			{
				Main.dust[num19].fadeIn = 2f;
			}
			Main.dust[num19].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
		if (p.wings != 31)
		{
			return;
		}
		if (Main.rand.Next(6) == 0)
		{
			int num20 = 4;
			if (p.direction == 1)
			{
				num20 = -40;
			}
			Dust obj = Main.dust[Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num20, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 86)];
			obj.noGravity = true;
			obj.scale = 1f;
			obj.fadeIn = 1.2f;
			obj.velocity *= 0.2f;
			obj.noLight = true;
			obj.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
		if (Main.rand.Next(3) == 0)
		{
			int num21 = 4;
			if (p.direction == 1)
			{
				num21 = -40;
			}
			Dust obj2 = Main.dust[Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num21, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 240)];
			obj2.noGravity = true;
			obj2.scale = 1.2f;
			obj2.velocity *= 0.2f;
			obj2.alpha = 200;
			obj2.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
		if (Main.rand.Next(2) != 0)
		{
			return;
		}
		if (Main.rand.Next(6) == 0)
		{
			int num22 = -24;
			if (p.direction == 1)
			{
				num22 = 12;
			}
			float num23 = p.position.Y;
			if (p.gravDir == -1f)
			{
				num23 += (float)(p.height / 2);
			}
			Dust obj3 = Main.dust[Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num22, num23), 12, p.height / 2, 86)];
			obj3.noGravity = true;
			obj3.scale = 1f;
			obj3.fadeIn = 1.2f;
			obj3.velocity *= 0.2f;
			obj3.noLight = true;
			obj3.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
		if (Main.rand.Next(3) == 0)
		{
			int num22 = -24;
			if (p.direction == 1)
			{
				num22 = 12;
			}
			float num24 = p.position.Y;
			if (p.gravDir == -1f)
			{
				num24 += (float)(p.height / 2);
			}
			Dust obj4 = Main.dust[Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num22, num24), 12, p.height / 2, 240)];
			obj4.noGravity = true;
			obj4.scale = 1.2f;
			obj4.velocity *= 0.2f;
			obj4.alpha = 200;
			obj4.shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
		}
	}

	// Pristine Player.UpdateArmorLights, verbatim (this -> p).
	private static void PvUpdateArmorLights(Player p)
	{
		if (p.vortexStealthActive)
		{
			return;
		}
		float num = 0f;
		float num2 = 0f;
		float num3 = 0f;
		switch (p.head)
		{
		case 11:
			num = 0.92f;
			num2 = 0.8f;
			num3 = 0.65f;
			break;
		case 216:
			num = 0.7f;
			num2 = 0.95f;
			num3 = 0.82f;
			break;
		case 285:
			num = 1f;
			num2 = 0.88f;
			num3 = 0.73f;
			break;
		case 169:
			num = 0f;
			num2 = 0.36f;
			num3 = 0.4f;
			break;
		case 170:
			num = 0.4f;
			num2 = 0.16f;
			num3 = 0.36f;
			break;
		case 171:
			num = 0.5f;
			num2 = 0.25f;
			num3 = 0.05f;
			break;
		case 189:
			num = 0.9f;
			num2 = 0.9f;
			num3 = 0.7f;
			break;
		case 178:
			num = 0.1f;
			num2 = 0.2f;
			num3 = 0.3f;
			break;
		case 211:
			num = 0.2f;
			num2 = 0.4f;
			num3 = 0.8f;
			break;
		}
		float num4 = 0f;
		float num5 = 0f;
		float num6 = 0f;
		switch (p.body)
		{
		case 175:
			num4 = 0f;
			num5 = 0.36f;
			num6 = 0.4f;
			break;
		case 176:
			num4 = 0.4f;
			num5 = 0.16f;
			num6 = 0.36f;
			break;
		case 177:
			num4 = 0.5f;
			num5 = 0.25f;
			num6 = 0.05f;
			break;
		case 190:
			num = 0.9f;
			num2 = 0.9f;
			num3 = 0.7f;
			break;
		case 205:
			num4 = 0.2f;
			num5 = 0.4f;
			num6 = 0.8f;
			break;
		}
		float num7 = 0f;
		float num8 = 0f;
		float num9 = 0f;
		switch (p.legs)
		{
		case 110:
			num7 = 0f;
			num8 = 0.36f;
			num9 = 0.4f;
			break;
		case 111:
			num7 = 0.4f;
			num8 = 0.16f;
			num9 = 0.36f;
			break;
		case 112:
			num7 = 0.5f;
			num8 = 0.25f;
			num9 = 0.05f;
			break;
		case 130:
			num = 0.9f;
			num2 = 0.9f;
			num3 = 0.7f;
			break;
		}
		if (num != 0f || num2 != 0f || num3 != 0f)
		{
			float num10 = 1f;
			if (num == num4 && num2 == num5 && num3 == num6)
			{
				num10 += 0.5f;
			}
			if (num == num7 && num2 == num8 && num3 == num9)
			{
				num10 += 0.5f;
			}
			Vector2 spinningpoint = new Vector2(p.width / 2 + 8 * p.direction, 2f);
			if (p.fullRotation != 0f)
			{
				spinningpoint = spinningpoint.RotatedBy(p.fullRotation, p.fullRotationOrigin);
			}
			int i = (int)(p.position.X + spinningpoint.X) / 16;
			int j = (int)(p.position.Y + spinningpoint.Y) / 16;
			Lighting.AddLight(i, j, num * num10, num2 * num10, num3 * num10);
		}
		if (num4 != 0f || num5 != 0f || num6 != 0f)
		{
			float num11 = 1f;
			if (num4 == num && num5 == num2 && num6 == num3)
			{
				num11 += 0.5f;
			}
			if (num4 == num7 && num5 == num8 && num6 == num9)
			{
				num11 += 0.5f;
			}
			Vector2 spinningpoint2 = new Vector2(p.width / 2 + 8, p.height / 2);
			if (p.fullRotation != 0f)
			{
				spinningpoint2 = spinningpoint2.RotatedBy(p.fullRotation, p.fullRotationOrigin);
			}
			int i2 = (int)(p.position.X + spinningpoint2.X) / 16;
			int j2 = (int)(p.position.Y + spinningpoint2.Y) / 16;
			Lighting.AddLight(i2, j2, num4 * num11, num5 * num11, num6 * num11);
		}
		if (num7 != 0f || num8 != 0f || num9 != 0f)
		{
			float num12 = 1f;
			if (num7 == num4 && num8 == num5 && num9 == num6)
			{
				num12 += 0.5f;
			}
			if (num7 == num && num8 == num2 && num9 == num3)
			{
				num12 += 0.5f;
			}
			Vector2 spinningpoint3 = new Vector2(p.width / 2 + 8 * p.direction, (float)p.height * 0.75f);
			if (p.fullRotation != 0f)
			{
				spinningpoint3 = spinningpoint3.RotatedBy(p.fullRotation, p.fullRotationOrigin);
			}
			int i3 = (int)(p.position.X + spinningpoint3.X) / 16;
			int j3 = (int)(p.position.Y + spinningpoint3.Y) / 16;
			Lighting.AddLight(i3, j3, num7 * num12, num8 * num12, num9 * num12);
		}
	}

	// Pristine Player.Yoraiz0rEye, verbatim (this -> p).
	private static void PvYoraiz0rEye(Player p)
	{
		int num = 0;
		num += p.bodyFrame.Y / 56;
		if (num >= Main.OffsetsPlayerHeadgear.Length)
		{
			num = 0;
		}
		Vector2 vector = Main.OffsetsPlayerHeadgear[num];
		vector *= p.Directions;
		Vector2 pos = new Vector2(p.width / 2, p.height / 2) + vector + (p.MountedCenter - p.Center);
		p.sitting.GetSittingOffsetInfo(p, out var posOffset, out var seatAdjustment);
		pos += posOffset + new Vector2(0f, seatAdjustment);
		if (p.face == 19)
		{
			pos.Y -= 5f * p.gravDir;
		}
		if (p.head == 276)
		{
			pos.X += 2.5f * (float)p.direction;
		}
		if (p.mount.Active)
		{
			switch (p.mount.Type)
			{
			case 52:
				pos.X += 14f * (float)p.direction;
				pos.Y -= 2f * p.gravDir;
				break;
			case 54:
				p.ApplyHeadOffsetFromMount(ref pos);
				pos.X -= 14f * (float)p.direction;
				break;
			case 56:
				p.ApplyHeadOffsetFromMount(ref pos);
				pos.X += 6f * p.Directions.X;
				pos.Y -= 10f * p.Directions.Y;
				break;
			case 55:
				p.ApplyHeadOffsetFromMount(ref pos);
				pos.Y -= 8f * p.Directions.Y;
				break;
			case 61:
				pos.X -= 2f * p.Directions.X;
				pos.Y += 8f * p.Directions.Y;
				break;
			}
		}
		float y = -11.5f * p.gravDir;
		Vector2 vector2 = new Vector2(3 * p.direction - ((p.direction == 1) ? 1 : 0), y) + Vector2.UnitY * p.gfxOffY + pos;
		Vector2 vector3 = new Vector2(3 * p.shadowDirection[1] - ((p.direction == 1) ? 1 : 0), y) + pos;
		Vector2 zero = Vector2.Zero;
		if (p.mount.Active && p.mount.AnyTrackRider)
		{
			Vector2 zero2 = Vector2.Zero;
			int num2 = Math.Sign(p.velocity.X);
			if (num2 == 0)
			{
				num2 = p.direction;
			}
			zero2 = new Vector2(MathHelper.Lerp(0f, -8f, p.fullRotation / (MathF.PI / 4f)), MathHelper.Lerp(0f, 2f, Math.Abs(p.fullRotation / (MathF.PI / 4f)))).RotatedBy(p.fullRotation);
			if (num2 == Math.Sign(p.fullRotation))
			{
				zero2 *= MathHelper.Lerp(1f, 0.6f, Math.Abs(p.fullRotation / (MathF.PI / 4f)));
			}
			zero += zero2;
		}
		if (p.sleeping.isSleeping)
		{
			zero += p.sleeping.visualOffsetOfBedBase * p.Directions;
		}
		if (p.fullRotation != 0f)
		{
			vector2 = vector2.RotatedBy(p.fullRotation, p.fullRotationOrigin);
			vector3 = vector3.RotatedBy(p.fullRotation, p.fullRotationOrigin);
		}
		float num3 = 0f;
		Vector2 vector4 = p.position + vector2 + zero;
		Vector2 vector5 = p.oldPosition + vector3 + zero;
		vector5.Y -= num3 / 2f;
		vector4.Y -= num3 / 2f;
		float num4 = 1f;
		switch (p.yoraiz0rEye % 10)
		{
		case 1:
			return;
		case 2:
			num4 = 0.5f;
			break;
		case 3:
			num4 = 0.625f;
			break;
		case 4:
			num4 = 0.75f;
			break;
		case 5:
			num4 = 0.875f;
			break;
		case 6:
			num4 = 1f;
			break;
		case 7:
			num4 = 1.1f;
			break;
		}
		if (p.yoraiz0rEye < 7)
		{
			DelegateMethods.v3_1 = Main.hslToRgb(Main.rgbToHsl(p.eyeColor).X, 1f, 0.5f).ToVector3() * 0.5f * num4;
			if (p.velocity != Vector2.Zero)
			{
				Utils.PlotTileLine(p.Center, p.Center + p.velocity * 2f, 4f, DelegateMethods.CastLightOpen);
			}
			else
			{
				Utils.PlotTileLine(p.Left, p.Right, 4f, DelegateMethods.CastLightOpen);
			}
		}
		int num5 = (int)Vector2.Distance(vector4, vector5) / 3 + 1;
		if (Vector2.Distance(vector4, vector5) % 3f != 0f)
		{
			num5++;
		}
		for (float num6 = 1f; num6 <= (float)num5; num6++)
		{
			Dust obj = Main.dust[Dust.NewDust(p.Center, 0, 0, 182)];
			obj.position = Vector2.Lerp(vector5, vector4, num6 / (float)num5);
			obj.noGravity = true;
			obj.velocity = Vector2.Zero;
			obj.customData = p;
			obj.scale = num4;
			obj.shader = GameShaders.Armor.GetSecondaryShader(p.cYorai, p);
		}
	}

	// Pristine Player.UpdateHairDyeDust, verbatim (this -> p).
	private static void PvUpdateHairDyeDust(Player p)
	{
		if (Main.netMode != 2 && !Main.gamePaused && !p.dead && !p.ghost && !p.stoned && !p.frozen && p.hairDye == ContentSamples.DyeShaderIDs.TeamDyeShaderIndex)
		{
			if (Main.rand.Next(45) == 0)
			{
				int type = Main.rand.Next(139, 143);
				int num = Dust.NewDust(p.position, p.width, 8, type, 0f, 0f, 0, default, 1.2f);
				Main.dust[num].velocity.X *= 1f + (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.dust[num].velocity.Y *= 1f + (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.dust[num].velocity.X += (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.dust[num].velocity.Y += (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.dust[num].velocity.Y--;
				Main.dust[num].scale *= 0.7f + (float)Main.rand.Next(-30, 31) * 0.01f;
				Main.dust[num].velocity += p.velocity * 0.2f;
			}
			if (Main.rand.Next(225) == 0)
			{
				int type2 = Main.rand.Next(276, 283);
				int num2 = Gore.NewGore(new Vector2(p.position.X + (float)Main.rand.Next(p.width), p.position.Y + (float)Main.rand.Next(8)), p.velocity, type2);
				Main.gore[num2].velocity.X *= 1f + (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.gore[num2].velocity.Y *= 1f + (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.gore[num2].scale *= 1f + (float)Main.rand.Next(-20, 21) * 0.01f;
				Main.gore[num2].velocity.X += (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.gore[num2].velocity.Y += (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.gore[num2].velocity.Y--;
				Main.gore[num2].velocity += p.velocity * 0.2f;
			}
		}
	}

	// Pristine Player.UpdateParticles, verbatim (this -> p).
	private static void PvUpdateParticles(Player p)
	{
		if (!(p.velocity == Vector2.Zero))
		{
			Vector2 bottom = p.Bottom;
			Vector2 v = bottom - Main.screenPosition;
			if (new Rectangle(0, 0, Main.screenWidth, Main.screenHeight).Contains(v.ToPoint()))
			{
				ParticleOrchestrator.RepelAt(bottom, p.height / 2, p.wet);
			}
		}
	}

	// Pristine Player.UpdateAdvancedShadows, verbatim (this -> p).
	private static void PvUpdateAdvancedShadows(Player p)
	{
		p.availableAdvancedShadowsCount++;
		if (p.availableAdvancedShadowsCount > 60)
		{
			p.availableAdvancedShadowsCount = 60;
		}
		if (++p._lastAddedAvancedShadow >= 60)
		{
			p._lastAddedAvancedShadow = 0;
		}
		p._advancedShadows[p._lastAddedAvancedShadow].CopyPlayer(p);
	}

	// Pristine Player.DoDeadCellsBeheadedParticles, verbatim (this -> p).
	private static void PvDoDeadCellsBeheadedParticles(Player p)
	{
		if (Main.netMode != 2 && !Main.gamePaused && !p.dead && !p.ghost && !p.stoned && !p.frozen && p.head == 282 && !p.sitting.isSitting && !p.sleeping.isSleeping && (!p.mount.Active || p.mount.Type < 0 || !MountID.Sets.PlayerIsHidden[p.mount.Type]))
		{
			Vector2 vector = p.MountedTop + new Vector2(0f, 8f * p.gravDir + p.gfxOffY + Utils.Remap(Math.Abs(p.velocity.X), 0f, 3f, 0f, -4f) * p.gravDir);
			if (p.fullRotation != 0f)
			{
				vector = vector.RotatedBy(p.fullRotation, p.position + p.fullRotationOrigin);
			}
			Vector2 vector2 = p.velocity;
			if (p.fullRotation != 0f && p.mount.Active && p.mount.AnyTrackRider)
			{
				vector2 = vector2.RotatedBy(p.fullRotation, Vector2.Zero);
			}
			ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, ParticleOrchestraType.DeadCellsBeheadedEffect, new ParticleOrchestraSettings
			{
				PositionInWorld = vector,
				MovementVector = vector2
			}, p.whoAmI);
		}
	}
}
