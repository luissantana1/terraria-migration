using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent.Achievements;

namespace Terraria.PortDiag;

// ABI 32 unit 5 `body_e` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u5_body_e.rs. Presentation and service ids 205000..=205999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
// Presentation: the liquid entry / exit splashes of Update (pristine Player.cs 27957-28158; the shimmer ones draw
// Main.rand.Next(6) per dust, here, in pristine order) and the DebugOptions.ShowSections rectangle (28528).
// Service: the shimmer-buff tile check (27931), ZoneSnow, the minecart track block (28306-28384), StepConveyorBelt,
// AchievementsHelper.HandleRunning, Minecart.HitTrackSwitch, Collision.up / down and Collision.SwitchTiles.
internal static unsafe partial class PlayerBridge
{
	private const int U5PresSplashEnterShimmer = 205000, U5PresSplashHoney = 205001, U5PresSplashEnterWater = 205002, U5PresSplashLava = 205003,
		U5PresSplashExitShimmer = 205004, U5PresSplashExitWater = 205005, U5PresDebugSections = 205006;
	private const int U5SvcShimmerBuffCheck = 205100, U5SvcZoneSnow = 205101, U5SvcMinecartTrack = 205102, U5SvcStepConveyorBelt = 205103,
		U5SvcHandleRunning = 205104, U5SvcHitTrackSwitch = 205105, U5SvcCollisionUpDown = 205106, U5SvcSwitchTiles = 205107;

	static partial void PresentationUnit5(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U5PresSplashEnterShimmer: U5ShimmerSplash(p, 0.8f, 2); break;
			case U5PresSplashExitShimmer: U5ShimmerSplash(p, 0.75f, 3); break;
			case U5PresSplashHoney:
				for (int k = 0; k < 20; k++)
				{
					int d = Dust.NewDust(new Vector2(p.position.X - 6f, p.position.Y + (float)(p.height / 2) - 8f), p.width + 12, 24, 152);
					Main.dust[d].velocity.Y--;
					Main.dust[d].velocity.X *= 2.5f;
					Main.dust[d].scale = 1.3f;
					Main.dust[d].alpha = 100;
					Main.dust[d].noGravity = true;
				}
				SoundEngine.PlaySound(19, (int)p.position.X, (int)p.position.Y);
				break;
			case U5PresSplashEnterWater:
				for (int k = 0; k < 50; k++)
				{
					int d = Dust.NewDust(new Vector2(p.position.X - 6f, p.position.Y + (float)(p.height / 2) - 8f), p.width + 12, 24, Dust.dustWater());
					Main.dust[d].velocity.Y -= 3f;
					Main.dust[d].velocity.X *= 2.5f;
					Main.dust[d].scale = 0.8f;
					Main.dust[d].alpha = 100;
					Main.dust[d].noGravity = true;
				}
				SoundEngine.PlaySound(19, (int)p.position.X, (int)p.position.Y, 0);
				break;
			case U5PresSplashExitWater:
				for (int k = 0; k < 50; k++)
				{
					int d = Dust.NewDust(new Vector2(p.position.X - 6f, p.position.Y + (float)(p.height / 2)), p.width + 12, 24, Dust.dustWater());
					Main.dust[d].velocity.Y -= 4f;
					Main.dust[d].velocity.X *= 2.5f;
					Main.dust[d].scale = 0.8f;
					Main.dust[d].alpha = 100;
					Main.dust[d].noGravity = true;
				}
				SoundEngine.PlaySound(19, (int)p.position.X, (int)p.position.Y, 0);
				break;
			case U5PresSplashLava:
				for (int k = 0; k < 20; k++)
				{
					int d = Dust.NewDust(new Vector2(p.position.X - 6f, p.position.Y + (float)(p.height / 2) - 8f), p.width + 12, 24, 35);
					Main.dust[d].velocity.Y -= 1.5f;
					Main.dust[d].velocity.X *= 2.5f;
					Main.dust[d].scale = 1.3f;
					Main.dust[d].alpha = 100;
					Main.dust[d].noGravity = true;
				}
				SoundEngine.PlaySound(19, (int)p.position.X, (int)p.position.Y);
				break;
			case U5PresDebugSections:
				if (Terraria.Testing.DebugOptions.ShowSections)
				{
					Point point = new Point(Netplay.GetSectionX((int)p.position.X >> 4), Netplay.GetSectionY((int)p.position.Y >> 4));
					Terraria.Testing.DebugVisualizer.World.AddRectangle(new Rectangle(point.X * 200 * 16, point.Y * 150 * 16, 3200, 2400), Color.Yellow);
				}
				break;
			default: return;
		}
		handled = true;
	}

	/// The shimmer splash (entry: scale 0.8, sound style 2; exit: scale 0.75, style 3), pristine 27957 / 28078.
	private static void U5ShimmerSplash(Player p, float scale, int style)
	{
		for (int k = 0; k < 50; k++)
		{
			int d = Dust.NewDust(new Vector2(p.position.X - 6f, p.position.Y + (float)(p.height / 2)), p.width + 12, 24, 308);
			Main.dust[d].velocity.Y -= 4f;
			Main.dust[d].velocity.X *= 2.5f;
			Main.dust[d].scale = scale;
			Main.dust[d].noGravity = true;
			switch (Main.rand.Next(6))
			{
				case 0: Main.dust[d].color = new Color(255, 255, 210); break;
				case 1: Main.dust[d].color = new Color(190, 245, 255); break;
				case 2: Main.dust[d].color = new Color(255, 150, 255); break;
				default: Main.dust[d].color = new Color(190, 175, 255); break;
			}
		}
		SoundEngine.PlaySound(19, (int)p.position.X, (int)p.position.Y, style);
	}

	static partial void ServiceUnit5(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U5SvcShimmerBuffCheck:
			{
				bool add = false;
				if (!p.shimmerUnstuckHelper.ShouldUnstuck)
				{
					int x = (int)(p.Center.X / 16f);
					int y = (int)((p.position.Y + 1f) / 16f);
					if (Main.tile[x, y] != null && Main.tile[x, y].shimmer() && Main.tile[x, y].liquid >= 0 && p.position.Y / 16f < (float)Main.UnderworldLayer)
					{
						add = true;
					}
				}
				SetBool(result, add);
				break;
			}
			case U5SvcZoneSnow: SetBool(result, p.ZoneSnow); break;
			case U5SvcMinecartTrack: SetBool(result, U5MinecartTrack(p, c.Ints[1] != 0)); break;
			case U5SvcStepConveyorBelt: Collision.StepConveyorBelt(p, p.gravDir); break;
			case U5SvcHandleRunning: AchievementsHelper.HandleRunning(c.Floats[0]); break;
			case U5SvcHitTrackSwitch:
				Minecart.HitTrackSwitch(new Vector2(p.position.X, p.position.Y), p.width, p.height, p.MinecartSettings);
				InvalidateContext(); NpcBridge.InvalidateContext();
				break;
			case U5SvcCollisionUpDown:
				result->Ints[0] = Collision.up ? 1 : 0;
				result->Ints[1] = Collision.down ? 1 : 0;
				break;
			case U5SvcSwitchTiles:
				Collision.SwitchTiles(p, p.position, p.width, p.height, p.oldPosition, 5);
				InvalidateContext(); NpcBridge.InvalidateContext();
				break;
			default: return;
		}
		handled = true;
	}

	/// `if (mount.Active && mount.AnyTrackRider) { .. }` of Update (pristine 28306-28384), unchanged; returns flag33.
	private static bool U5MinecartTrack(Player p, bool flag32)
	{
		bool flag33 = false;
		p.fartKartCloudDelay = Math.Max(0, p.fartKartCloudDelay - 1);
		float num109;
		if (p.ignoreWater || p.merman)
		{
			num109 = 1f;
		}
		else if (p.shimmerWet)
		{
			num109 = 0.25f;
		}
		else if (p.honeyWet)
		{
			num109 = 0.25f;
		}
		else
		{
			num109 = ((!p.wet) ? 1f : 0.5f);
		}
		Vector2 vector5 = p.position;
		Vector2 vector6 = p.velocity;
		p.velocity *= num109;
		DelegateMethods.Minecart.rotation = p.fullRotation;
		DelegateMethods.Minecart.rotationOrigin = p.fullRotationOrigin;
		// position / velocity are properties in the migrated tree: the same temporaries the rewriter uses in Update.
		Vector2 position = p.position;
		Vector2 velocity = p.velocity;
		BitsByte bitsByte = Minecart.TrackCollision(p, ref position, ref velocity, ref p.lastBoost, p.width, p.height, p.controlDown, p.controlUp, p.fallStart2, trackOnly: false, p.mount.Delegations);
		p.position = position;
		p.velocity = velocity;
		p.velocity /= num109;
		if (!p.mount.Cart && !bitsByte[2] && !bitsByte[0] && !bitsByte[4] && !bitsByte[5])
		{
			p.position = vector5;
			p.velocity = vector6;
		}
		if (bitsByte[0])
		{
			p.onTrack = true;
			p.gfxOffY = Minecart.TrackRotation(p, ref p.fullRotation, p.position + p.velocity, p.width, p.height, p.controlDown, p.controlUp, p.mount.Delegations);
			p.fullRotationOrigin = new Vector2(p.width / 2, p.height);
		}
		if (flag32 && !p.onTrack)
		{
			p.mount.Delegations.MinecartJumpingSound(p, p.position, p.width, p.height);
		}
		if (bitsByte[1])
		{
			if (p.controlLeft || p.controlRight)
			{
				if (p.cartFlip)
				{
					p.cartFlip = false;
				}
				else
				{
					p.cartFlip = true;
				}
			}
			if (p.velocity.X > 0f)
			{
				p.direction = 1;
			}
			else if (p.velocity.X < 0f)
			{
				p.direction = -1;
			}
			p.mount.Delegations.MinecartBumperSound(p, p.position, p.width, p.height);
		}
		if (bitsByte[3] && p.whoAmI == Main.myPlayer)
		{
			flag33 = true;
		}
		if (bitsByte[2])
		{
			p.cartRampTime = (int)(Math.Min(1f, Math.Abs(p.velocity.X) / p.mount.RunSpeed) * 20f);
		}
		if (bitsByte[4])
		{
			p.trackBoost -= 4f;
		}
		if (bitsByte[5])
		{
			p.trackBoost += 4f;
		}
		return flag33;
	}
}
