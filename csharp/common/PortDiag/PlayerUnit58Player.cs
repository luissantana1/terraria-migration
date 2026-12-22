using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.Graphics.Shaders;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72 10b-8 part 2 (unit 58 `frame`, entry 929): the host side of rust/crates/terraria_rs/src/player/u58_player_frame.rs.
// Presentation 258020 and services 258100..=258107. Each body is a piece of pristine Player.PlayerFrame (36104-36997),
// verbatim except `this` -> `p`, with Main.rand draws included; the state writes of those pieces (socialShadowRocketBoots, ...)
// are the native side's.
internal static unsafe partial class PlayerBridge
{
	private static MethodInfo _pfVisibleAccessories, _pfArmorEffects, _pfApplySoundDust;

	static partial void PresentationUnit58Player(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] == 258020) { PlayerFrameSetDust(p); handled = true; }
	}

	static partial void ServiceUnit58(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 258100:
				(_pfVisibleAccessories ??= typeof(Player).GetMethod("UpdateVisibleAccessories", BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic)).Invoke(p, null);
				handled = true;
				break;
			case 258101:
			{
				// SetMatch(new SetMatchRequest { Player, Head, Body, Legs, Male, ArmorSlotRequested }, ref somethingSpecial).
				bool special = false;
				int num = Player.SetMatch(new Player.SetMatchRequest { Player = p, Head = c.Ints[2], Body = c.Ints[3], Legs = c.Ints[4], Male = p.Male, ArmorSlotRequested = c.Ints[1] }, ref special);
				result->IntValue = num;
				result->Ints[0] = special ? 1 : 0;
				handled = true;
				break;
			}
			case 258102:
				(_pfArmorEffects ??= typeof(Player).GetMethod("SetArmorEffectVisuals", BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic)).Invoke(p, new object[] { p });
				handled = true;
				break;
			case 258103:
				// 36296-36316 without the two armour flags (native): the hermes defaults, ApplyArmorSoundAndDustChanges, the legs-140 sound.
				if (PlayerVisualsBridge.Live && PlayerVisualsBridge.HermesAndArmorSound(p)) { handled = true; break; }
				p.hermesStepSound.SoundType = 17;
				p.hermesStepSound.SoundStyle = -1;
				p.hermesStepSound.IntendedCooldown = 9;
				(_pfApplySoundDust ??= typeof(Player).GetMethod("ApplyArmorSoundAndDustChanges", BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic)).Invoke(p, null);
				if (p.legs == 140)
				{
					p.hermesStepSound.SoundType = 2;
					p.hermesStepSound.SoundStyle = 24;
					p.hermesStepSound.IntendedCooldown = 6;
				}
				handled = true;
				break;
			case 258104:
				if (!(PlayerVisualsBridge.Live && PlayerVisualsBridge.MountBlock(p))) PlayerFrameMountBlock(p);
				result->IntValue = p.mount.BodyFrame;
				handled = true;
				break;
			case 258105:
				if (PlayerVisualsBridge.Live && PlayerVisualsBridge.Football(p)) { handled = true; break; }
				p.drawingFootball = false;
				if (p.ShouldDrawFootball())
				{
					p.SetCompositeArmBack(enabled: true, Player.CompositeArmStretchAmount.Full, MathF.PI / 10f * (float)p.direction * -1f);
					p.drawingFootball = true;
				}
				handled = true;
				break;
			case 258106:
				p.ChangeDir(c.Ints[1]);
				handled = true;
				break;
			case 258107:
				p.rabbitOrderFrame.Update();
				handled = true;
				break;
		}
	}

	// Pristine 36345-36486: the 267/236 set dust, then the set-bonus dust of a player that is not a display doll.
	private static void PlayerFrameSetDust(Player p)
	{
		if (p.head == 267 && p.body == 236 && (p.legs == 219 || p.legs == 220) && p.miscCounter % 15 == 0 && Main.rand.Next(3) == 0)
		{
			Vector2 center = p.Center;
			float num2 = 1f + Main.rand.NextFloat() * 0.5f;
			if (Main.rand.Next(2) == 0)
			{
				num2 *= -1f;
			}
			center += new Vector2(num2 * -25f, -8f);
			Dust obj = Main.dust[Dust.NewDust(center, 2, 2, 304, 0f, 0f, 100)];
			obj.rotation = Main.rand.NextFloat() * (MathF.PI * 2f);
			obj.alpha = 254;
			obj.velocity.X = num2 * 0.2f;
			obj.noGravity = true;
			obj.customData = p;
			obj.shader = GameShaders.Armor.GetSecondaryShader(p.cBody, p);
		}
		if (!p.isDisplayDollOrInanimate)
		{
			if (((p.body == 68 && p.legs == 57 && p.head == 106) || (p.body == 74 && p.legs == 63 && p.head == 106)) && Main.rand.Next(10) == 0)
			{
				int num3 = Dust.NewDust(new Vector2(p.position.X - p.velocity.X * 2f, p.position.Y - 2f - p.velocity.Y * 2f), p.width, p.height, 43, 0f, 0f, 100, new Color(255, 0, 255), 0.3f);
				Main.dust[num3].fadeIn = 0.8f;
				Main.dust[num3].noGravity = true;
				Main.dust[num3].velocity *= 2f;
				Main.dust[num3].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
			}
			if (p.wings == 27 && p.wingsLogic == p.wings)
			{
				float num4 = 0.4f * p.stealth;
				Lighting.AddLight((int)p.Center.X / 16, (int)p.Center.Y / 16, num4, num4 * 0.9f, num4 * 0.2f);
			}
			if (p.head == 5 && p.body == 5 && p.legs == 5)
			{
				
			}
			if (p.head == 5 && p.body == 5 && p.legs == 5 && Main.rand.Next(10) == 0)
			{
				int num5 = Dust.NewDust(new Vector2(p.position.X, p.position.Y), p.width, p.height, 14, 0f, 0f, 200, default, 1.2f);
				Main.dust[num5].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
			}
			if (p.head == 76 && p.body == 49 && p.legs == 45)
			{
				
			}
			if (p.head == 74 && p.body == 48 && p.legs == 44)
			{
				
			}
			if (p.head == 74 && p.body == 48 && p.legs == 44 && Main.rand.Next(10) == 0)
			{
				int num6 = Dust.NewDust(new Vector2(p.position.X, p.position.Y), p.width, p.height, 14, 0f, 0f, 200, default, 1.2f);
				Main.dust[num6].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
			}
			if (p.head == 57 && p.body == 37 && p.legs == 35)
			{
				int maxValue = 10;
				if (p.CanSpawnWalkingEffects())
				{
					maxValue = 2;
				}
				if (Main.rand.Next(maxValue) == 0)
				{
					int num7 = Dust.NewDust(new Vector2(p.position.X, p.position.Y), p.width, p.height, 115, 0f, 0f, 140, default, 0.75f);
					Main.dust[num7].noGravity = true;
					Main.dust[num7].fadeIn = 1.5f;
					Main.dust[num7].velocity *= 0.3f;
					Main.dust[num7].velocity += p.velocity * 0.2f;
					Main.dust[num7].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
				}
			}
			if (p.head == 6 && p.body == 6 && p.legs == 6 && p.CanSpawnWalkingEffects() && !p.rocketFrame)
			{
				for (int i = 0; i < 2; i++)
				{
					int num8 = Dust.NewDust(new Vector2(p.position.X - p.velocity.X * 2f, p.position.Y - 2f - p.velocity.Y * 2f), p.width, p.height, 6, 0f, 0f, 100, default, 2f);
					Main.dust[num8].noGravity = true;
					Main.dust[num8].noLight = true;
					Main.dust[num8].velocity.X -= p.velocity.X * 0.5f;
					Main.dust[num8].velocity.Y -= p.velocity.Y * 0.5f;
					Main.dust[num8].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
				}
			}
			if (p.head == 8 && p.body == 8 && p.legs == 8 && p.CanSpawnWalkingEffects())
			{
				int num9 = Dust.NewDust(new Vector2(p.position.X - p.velocity.X * 2f, p.position.Y - 2f - p.velocity.Y * 2f), p.width, p.height, 40, 0f, 0f, 50, default, 1.4f);
				Main.dust[num9].noGravity = true;
				Main.dust[num9].velocity.X = p.velocity.X * 0.25f;
				Main.dust[num9].velocity.Y = p.velocity.Y * 0.25f;
				Main.dust[num9].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
			}
			if (p.head == 9 && p.body == 9 && p.legs == 9 && p.CanSpawnWalkingEffects() && !p.rocketFrame)
			{
				for (int j = 0; j < 2; j++)
				{
					int num10 = Dust.NewDust(new Vector2(p.position.X - p.velocity.X * 2f, p.position.Y - 2f - p.velocity.Y * 2f), p.width, p.height, 6, 0f, 0f, 100, default, 2f);
					Main.dust[num10].noGravity = true;
					Main.dust[num10].noLight = true;
					Main.dust[num10].velocity.X -= p.velocity.X * 0.5f;
					Main.dust[num10].velocity.Y -= p.velocity.Y * 0.5f;
					Main.dust[num10].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
				}
			}
			if (p.body == 18 && p.legs == 17 && (p.head == 32 || p.head == 33 || p.head == 34) && Main.rand.Next(10) == 0)
			{
				int num11 = Dust.NewDust(new Vector2(p.position.X - p.velocity.X * 2f, p.position.Y - 2f - p.velocity.Y * 2f), p.width, p.height, 43, 0f, 0f, 100, default, 0.3f);
				Main.dust[num11].fadeIn = 0.8f;
				Main.dust[num11].velocity *= 0f;
				Main.dust[num11].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
			}
			if ((p.body == 24 || p.body == 229) && (p.legs == 23 || p.legs == 212) && (p.head == 43 || p.head == 41 || p.head == 42 || p.head == 254 || p.head == 255 || p.head == 256 || p.head == 257 || p.head == 258) && p.CanSpawnWalkingEffects() && p.velocity.Y != 0f && Main.rand.Next(10) == 0)
			{
				int num12 = Dust.NewDust(new Vector2(p.position.X - p.velocity.X * 2f, p.position.Y - 2f - p.velocity.Y * 2f), p.width, p.height, 43, 0f, 0f, 100, default, 0.3f);
				Main.dust[num12].fadeIn = 0.8f;
				Main.dust[num12].velocity *= 0f;
				Main.dust[num12].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
			}
			if (p.body == 36 && p.head == 56 && p.CanSpawnWalkingEffects() && p.velocity.Y == 0f)
			{
				for (int k = 0; k < 2; k++)
				{
					int num13 = Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)((p.gravDir == 1f) ? (p.height - 2) : (-4))), p.width, 6, 106, 0f, 0f, 100, default, 0.1f);
					Main.dust[num13].fadeIn = 1f;
					Main.dust[num13].noGravity = true;
					Main.dust[num13].velocity *= 0.2f;
					Main.dust[num13].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
				}
			}
			if (p.body == 27 && p.head == 46 && p.legs == 26 && p.CanSpawnWalkingEffects() && p.velocity.Y == 0f && p.miscCounter % 2 == 0)
			{
				for (int l = 0; l < 2; l++)
				{
					int num14 = ((l != 0) ? Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2), p.position.Y + (float)p.height + p.gfxOffY), p.width / 2, 6, 76, 0f, 0f, 0, default, 1.35f) : Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)p.height + p.gfxOffY), p.width / 2, 6, 76, 0f, 0f, 0, default, 1.35f));
					Main.dust[num14].scale *= 1f + (float)Main.rand.Next(20, 40) * 0.01f;
					Main.dust[num14].noGravity = true;
					Main.dust[num14].noLight = true;
					Main.dust[num14].velocity *= 0.001f;
					Main.dust[num14].velocity.Y -= 0.003f;
					Main.dust[num14].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
				}
			}
		}
	}

	// Pristine 36511-36566: the mount's frame update (flying, swimming, grounded), with the type-0 flying dust.
	private static void PlayerFrameMountBlock(Player p)
	{
			if (p.velocity.Y != 0f && p.mount.RunningGraceTime <= 0)
			{
				if (p.mount.FlyTime > 0 && p.jump == 0 && p.controlJump && !p.mount.CanHover())
				{
					if (p.mount.Type == 0)
					{
						if (p.direction > 0)
						{
							if (Main.rand.Next(4) == 0)
							{
								int num15 = Dust.NewDust(new Vector2(p.Center.X - 22f, p.position.Y + (float)p.height - 6f), 20, 10, 64, p.velocity.X * 0.25f, p.velocity.Y * 0.25f, 255);
								Main.dust[num15].velocity *= 0.1f;
								Main.dust[num15].noLight = true;
							}
							if (Main.rand.Next(4) == 0)
							{
								int num16 = Dust.NewDust(new Vector2(p.Center.X + 12f, p.position.Y + (float)p.height - 6f), 20, 10, 64, p.velocity.X * 0.25f, p.velocity.Y * 0.25f, 255);
								Main.dust[num16].velocity *= 0.1f;
								Main.dust[num16].noLight = true;
							}
						}
						else
						{
							if (Main.rand.Next(4) == 0)
							{
								int num17 = Dust.NewDust(new Vector2(p.Center.X - 32f, p.position.Y + (float)p.height - 6f), 20, 10, 64, p.velocity.X * 0.25f, p.velocity.Y * 0.25f, 255);
								Main.dust[num17].velocity *= 0.1f;
								Main.dust[num17].noLight = true;
							}
							if (Main.rand.Next(4) == 0)
							{
								int num18 = Dust.NewDust(new Vector2(p.Center.X + 2f, p.position.Y + (float)p.height - 6f), 20, 10, 64, p.velocity.X * 0.25f, p.velocity.Y * 0.25f, 255);
								Main.dust[num18].velocity *= 0.1f;
								Main.dust[num18].noLight = true;
							}
						}
					}
					p.mount.TryBeginningFlight(p, 3);
					p.mount.UpdateFrame(p, 3, p.velocity);
					p.mount.TryLanding(p);
				}
				else if (p.wet)
				{
					p.mount.UpdateFrame(p, 4, p.velocity);
				}
				else
				{
					p.mount.TryBeginningFlight(p, 2);
					p.mount.UpdateFrame(p, 2, p.velocity);
					p.mount.TryLanding(p);
				}
			}
			else
			{
				p.mount.UpdateFrame(p, p.mount.GetIntendedGroundedFrame(p), p.velocity);
			}
	}
}
